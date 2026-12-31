//! Native `f10-core` parity oracle generating deterministic fonts, images, specs,
//! and expected native outputs for `tests/wasm_smoke.mjs`.

use std::collections::BTreeSet;
use std::env;
use std::error::Error;
use std::fs;
#[cfg(feature = "raster")]
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

#[cfg(any(feature = "svg", feature = "raster"))]
use f10_core::PageSelector;
use f10_core::{
    DebugPdfOptions, DiagnosticCode, ErrorCode, FontSet, ImageAssets, MarkdownOptions,
    MarkdownView, compile,
};
use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

#[cfg(feature = "pptx")]
use f10_core::PptxOptions;
#[cfg(feature = "svg")]
use f10_core::WrapperDisplay;
#[cfg(feature = "raster")]
use f10_core::raster::{
    CameraRect, CameraSpec, EmphasisBox, EmphasisBoxRegion, EmphasisFillBlend, EmphasisStyle,
    FrameState, FrameTarget, MorphPair, RasterOptions, RasterSize, SlideDirection, SpotlightCutout,
    SpotlightSpec, StrokeReveal, TargetOverride, Transform2D, TransformAnchor, TransitionKind,
    TransitionSpec, WipeBounds, WipeReveal,
};
#[cfg(feature = "raster")]
use f10_core::{ChartPart, ChartRole, ChartTarget, CompiledDocument};
#[cfg(feature = "pptx")]
use indexmap::IndexMap;

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = match env::args_os().nth(1) {
        Some(arg) => PathBuf::from(arg),
        None => {
            return Err("usage: parity_oracle <output-dir>".into());
        }
    };

    let fonts_dir = out_dir.join("fonts");
    let assets_dir = out_dir.join("assets");
    let fixtures_dir = out_dir.join("fixtures");
    fs::create_dir_all(&fonts_dir)?;
    fs::create_dir_all(&assets_dir)?;
    fs::create_dir_all(&fixtures_dir)?;

    let mut manifest = Vec::with_capacity(DEFAULT_LATIN_FONTS.len());
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fs::write(fonts_dir.join(bundled.file_name), bundled.bytes)?;
        manifest.push(bundled.file_name);
        fonts.register(bundled.bytes)?;
    }
    fs::write(
        fonts_dir.join("manifest.json"),
        serde_json::to_string(&manifest)?,
    )?;

    let static_mono = build_static_ttf(DEFAULT_LATIN_FONTS[2].bytes)?;
    fs::write(fonts_dir.join("static_mono.ttf"), &static_mono)?;

    let variable_font = inject_fvar_wght(DEFAULT_LATIN_FONTS[2].bytes)?;
    fs::write(fonts_dir.join("variable_wght.ttf"), &variable_font)?;

    let late_added_font =
        build_renamed_font(DEFAULT_LATIN_FONTS[2].bytes, "Late Added", "LateAdded")?;
    fs::write(fonts_dir.join("late_added.ttf"), &late_added_font)?;

    let photo_png = make_png_rgb(16, 12)?;
    let photo_jpeg_exif6 = make_jpeg_with_orientation6(16, 12)?;
    let photo_webp = make_webp_rgb(12, 10)?;
    let diagram_svg = make_svg_with_text();

    fs::write(assets_dir.join("photo_png.png"), &photo_png)?;
    fs::write(assets_dir.join("photo_jpeg_exif6.jpg"), &photo_jpeg_exif6)?;
    fs::write(assets_dir.join("photo_webp.webp"), &photo_webp)?;
    fs::write(assets_dir.join("diagram_svg.svg"), &diagram_svg)?;

    let mut raster_images = ImageAssets::new();
    raster_images.insert("photo_png", photo_png.clone());
    raster_images.insert("photo_jpeg_exif6", photo_jpeg_exif6.clone());
    raster_images.insert("photo_webp", photo_webp.clone());

    #[cfg(feature = "svg")]
    let full_images = {
        let mut imgs = raster_images.clone();
        imgs.insert("diagram_svg", diagram_svg);
        imgs
    };

    #[cfg(feature = "svg")]
    write_clean_fixture(&fixtures_dir.join("clean"), &fonts, &full_images)?;

    #[cfg(feature = "pptx")]
    {
        #[cfg(feature = "svg")]
        let pptx_images = &full_images;
        #[cfg(not(feature = "svg"))]
        let pptx_images = &raster_images;
        write_pptx_fixture(&fixtures_dir.join("pptx"), &fonts, pptx_images)?;
    }

    write_raster_fixture(&fixtures_dir.join("raster"), &fonts, &raster_images)?;
    write_charts_parity_fixture(&fixtures_dir.join("charts_parity"), &fonts)?;
    write_animation_fixture(&fixtures_dir.join("animation"), &fonts)?;
    write_morph_fixture(&fixtures_dir.join("morph"), &fonts)?;
    #[cfg(all(feature = "raster", feature = "svg"))]
    write_morph_vector_fixture(&fixtures_dir.join("morph_vector"), &fonts, &full_images)?;
    #[cfg(feature = "raster")]
    write_morph_chart_fixture(&fixtures_dir.join("morph_chart"), &fonts)?;
    #[cfg(feature = "raster")]
    write_morph_contour_diagram_fixture(&fixtures_dir.join("morph_contour_diagram"), &fonts)?;
    #[cfg(feature = "raster")]
    write_morph_pair_overrides_fixture(&fixtures_dir.join("morph_pair_overrides"), &fonts)?;
    #[cfg(feature = "raster")]
    write_morph_chart_ticking_fixture(&fixtures_dir.join("morph_chart_ticking"), &fonts)?;
    #[cfg(feature = "raster")]
    write_morph_chart_split_rect_fixture(&fixtures_dir.join("morph_chart_split_rect"), &fonts)?;
    #[cfg(feature = "raster")]
    write_morph_chart_split_contour_fixture(
        &fixtures_dir.join("morph_chart_split_contour"),
        &fonts,
    )?;
    write_failing_fixture(&fixtures_dir.join("failing"), &fonts)?;
    write_hero_overwrite_fixture(&fixtures_dir, &fonts, &photo_jpeg_exif6)?;

    let svg_only_spec = build_single_image_spec("diagram_svg");
    fs::write(
        fixtures_dir.join("svg_only_spec.json"),
        serde_json::to_string(&svg_only_spec)?,
    )?;

    Ok(())
}

#[cfg(feature = "raster")]
fn write_raster_oracle(
    dir: &Path,
    compiled: &CompiledDocument,
    prefix: &str,
    page: &PageSelector,
    options: &RasterOptions,
) -> Result<(), Box<dyn Error>> {
    let mut session = compiled.raster_session(options)?;
    let (width, height) = session.page_pixel_size(page)?;
    let frame = session.render_frame(page, None)?;
    if frame.width() != width || frame.height() != height {
        return Err(format!(
            "raster oracle {prefix}: size mismatch ({}x{} vs {width}x{height})",
            frame.width(),
            frame.height()
        )
        .into());
    }
    let png = session.render_png(page, None)?;
    fs::write(
        dir.join(format!("{prefix}_size.json")),
        format!(r#"{{"width":{width},"height":{height}}}"#),
    )?;
    fs::write(dir.join(format!("{prefix}.rgba")), frame.pixels())?;
    fs::write(dir.join(format!("{prefix}.png")), &png)?;
    Ok(())
}

#[cfg(feature = "svg")]
fn write_clean_fixture(
    dir: &Path,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let spec_json = serde_json::to_string(&build_rich_spec(true))?;
    let compiled = compile(&spec_json, fonts, images)?;

    if !compiled.diagnostics().is_empty() {
        return Err(format!(
            "clean fixture unexpectedly produced diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }

    let diagnostics_json = serde_json::to_string(compiled.diagnostics())?;
    let summary_json = serde_json::to_string(&compiled.summary())?;
    let layout_collapsed =
        compiled.to_markdown(MarkdownView::Layout, &MarkdownOptions::default())?;
    let layout_expanded = compiled.to_markdown(
        MarkdownView::Layout,
        &MarkdownOptions {
            pages: None,
            wrappers: WrapperDisplay::Expanded,
        },
    )?;
    if layout_collapsed == layout_expanded {
        return Err("clean fixture must distinguish collapsed vs expanded markdown".into());
    }

    let pdf = compiled.emit_pdf()?;
    let debug_default = compiled.emit_debug_pdf(&DebugPdfOptions::default())?;
    let debug_filtered_options = DebugPdfOptions {
        pages: Some(vec![PageSelector::Id("exhibit".to_owned())]),
        wrappers: WrapperDisplay::Expanded,
    };
    let debug_filtered_options_json = serde_json::to_string(&debug_filtered_options)?;
    let debug_filtered = compiled.emit_debug_pdf(&debug_filtered_options)?;
    if debug_default == debug_filtered {
        return Err("clean fixture must distinguish default vs filtered debug PDF".into());
    }

    fs::write(dir.join("spec.json"), &spec_json)?;
    fs::write(dir.join("diagnostics.json"), &diagnostics_json)?;
    fs::write(dir.join("summary.json"), &summary_json)?;
    fs::write(dir.join("layout_collapsed.md"), &layout_collapsed)?;
    fs::write(dir.join("layout_expanded.md"), &layout_expanded)?;
    fs::write(dir.join("output.pdf"), &pdf)?;
    fs::write(dir.join("debug_default.pdf"), &debug_default)?;
    fs::write(
        dir.join("debug_filtered_options.json"),
        &debug_filtered_options_json,
    )?;
    fs::write(dir.join("debug_filtered.pdf"), &debug_filtered)?;

    #[cfg(feature = "raster")]
    {
        let p1 = PageSelector::Number(NonZeroU32::MIN);
        let exhibit = PageSelector::Id("exhibit".to_owned());
        write_raster_oracle(
            dir,
            &compiled,
            "raster_cover_scale1",
            &p1,
            &RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            },
        )?;
        write_raster_oracle(
            dir,
            &compiled,
            "raster_cover_canvas",
            &p1,
            &RasterOptions {
                size: RasterSize::Canvas {
                    width: 960,
                    height: 540,
                },
            },
        )?;
        write_raster_oracle(
            dir,
            &compiled,
            "raster_exhibit_scale1",
            &exhibit,
            &RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            },
        )?;
    }

    Ok(())
}

fn write_raster_fixture(
    dir: &Path,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let spec_json = serde_json::to_string(&build_rich_spec(false))?;
    let compiled = compile(&spec_json, fonts, images)?;

    if !compiled.diagnostics().is_empty() {
        return Err(format!(
            "raster fixture unexpectedly produced diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }

    fs::write(dir.join("spec.json"), &spec_json)?;
    fs::write(
        dir.join("diagnostics.json"),
        serde_json::to_string(compiled.diagnostics())?,
    )?;
    fs::write(
        dir.join("summary.json"),
        serde_json::to_string(&compiled.summary())?,
    )?;
    fs::write(
        dir.join("layout_collapsed.md"),
        compiled.to_markdown(MarkdownView::Layout, &MarkdownOptions::default())?,
    )?;
    fs::write(dir.join("output.pdf"), compiled.emit_pdf()?)?;
    fs::write(
        dir.join("debug_default.pdf"),
        compiled.emit_debug_pdf(&DebugPdfOptions::default())?,
    )?;

    #[cfg(feature = "raster")]
    {
        let p1 = PageSelector::Number(NonZeroU32::MIN);
        let exhibit = PageSelector::Id("exhibit".to_owned());
        write_raster_oracle(
            dir,
            &compiled,
            "raster_cover_scale1",
            &p1,
            &RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            },
        )?;
        write_raster_oracle(
            dir,
            &compiled,
            "raster_exhibit_canvas",
            &exhibit,
            &RasterOptions {
                size: RasterSize::Canvas {
                    width: 640,
                    height: 480,
                },
            },
        )?;
    }

    Ok(())
}

fn write_animation_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let mut themes = standard_themes();
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#16a34a",
        "negativeColor": "#dc2626",
        "mutedBarColor": "#94a3b8",
        "axisColor": "ink",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "surface",
        "legendCardFill": "bg",
        "legendCardBorder": "border",
        "calloutFill": "surface",
        "referenceLineColor": "#dc2626",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 200.0, "shortHeight": 120.0 },
        "minPlotSize": { "width": 60.0, "height": 40.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        light.insert("chart".to_owned(), chart_theme);
    }

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "scene1",
                "fill": { "type": "solid", "color": "#f8fafc" },
                "root": {
                    "type": "box",
                    "padding": { "top": 18.0, "right": 18.0, "bottom": 18.0, "left": 18.0 },
                    "child": {
                        "type": "stack",
                        "gap": 12.0,
                        "children": [
                            {
                                "node": {
                                    "type": "text",
                                    "id": "headline",
                                    "textStyle": "heading",
                                    "runs": [{ "type": "text", "text": "Quarterly Revenue Growth" }]
                                }
                            },
                            {
                                "node": {
                                    "type": "rule",
                                    "id": "sep",
                                    "direction": "horizontal",
                                    "weight": 2.0,
                                    "color": "accent",
                                    "style": "dashed",
                                    "endArrow": "triangle"
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 580.0,
                                    "height": 200.0,
                                    "child": {
                                        "type": "chart",
                                        "id": "rev-chart",
                                        "spec": {
                                            "type": "timelineBars",
                                            "categories": ["Q1", "Q2", "Q3", "Q4"],
                                            "values": [40.0, 65.0, 55.0, 90.0],
                                            "showValues": true,
                                            "marks": [{
                                                "type": "referenceLine",
                                                "value": 60.0,
                                                "lineStyle": "dashed"
                                            }]
                                        }
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "id": "caption-slot",
                                    "width": 580.0,
                                    "height": 48.0,
                                    "padding": { "top": 8.0, "right": 16.0, "bottom": 8.0, "left": 16.0 },
                                    "align": "center",
                                    "valign": "center",
                                    "radius": 6.0,
                                    "fill": { "type": "solid", "color": "#111827" },
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "align": "center",
                                        "runs": [{ "type": "text", "text": "" }]
                                    }
                                }
                            }
                        ]
                    }
                }
            },
            {
                "type": "page",
                "id": "scene2",
                "fill": { "type": "solid", "color": "#0f172a" },
                "root": {
                    "type": "box",
                    "padding": { "top": 32.0, "right": 32.0, "bottom": 32.0, "left": 32.0 },
                    "child": {
                        "type": "box",
                        "id": "summary-card",
                        "width": 576.0,
                        "height": 296.0,
                        "radius": 8.0,
                        "fill": { "type": "solid", "color": "#1e293b" },
                        "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                        "child": {
                            "type": "text",
                            "id": "closing",
                            "textStyle": "heading",
                            "runs": [{ "type": "span", "style": { "color": "#f8fafc" }, "runs": [{ "type": "text", "text": "FY26 Outlook Summary" }] }]
                        }
                    }
                }
            }
        ]
    });

    let spec_json = serde_json::to_string(&spec)?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;
    if !compiled.diagnostics().is_empty() {
        return Err(format!(
            "animation fixture produced diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }

    fs::write(dir.join("spec.json"), &spec_json)?;

    #[cfg(feature = "raster")]
    {
        let p1 = PageSelector::Number(NonZeroU32::MIN);
        let p2 = PageSelector::Id("scene2".to_owned());
        let mut session = compiled.raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 640,
                height: 360,
            },
        })?;

        let frame_state = FrameState {
            overrides: vec![
                TargetOverride {
                    target: FrameTarget::Node {
                        id: "headline".to_owned(),
                    },
                    opacity: Some(0.85),
                    transform: Some(Transform2D {
                        translate_y: -4.0,
                        ..Default::default()
                    }),
                    wipe: None,
                    stroke_reveal: None,
                },
                TargetOverride {
                    target: FrameTarget::Node {
                        id: "sep".to_owned(),
                    },
                    opacity: None,
                    transform: None,
                    wipe: None,
                    stroke_reveal: Some(StrokeReveal {
                        progress: 0.6,
                        fill_mode: None,
                        order: None,
                    }),
                },
                TargetOverride {
                    target: FrameTarget::ChartRole {
                        id: "rev-chart".to_owned(),
                        role: ChartRole::Data,
                    },
                    opacity: Some(0.3),
                    transform: None,
                    wipe: Some(WipeReveal {
                        progress: 0.85,
                        bounds: WipeBounds::Target,
                    }),
                    stroke_reveal: None,
                },
                TargetOverride {
                    target: FrameTarget::Chart {
                        id: "rev-chart".to_owned(),
                        target: ChartTarget::Bar { category_index: 3 },
                        part: Some(ChartPart::Shape),
                    },
                    opacity: Some(1.0),
                    transform: Some(Transform2D {
                        scale_y: 0.75,
                        anchor: TransformAnchor::Baseline {},
                        ..Default::default()
                    }),
                    wipe: None,
                    stroke_reveal: None,
                },
            ],
            emphasis_boxes: vec![EmphasisBox {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Chart {
                        id: "rev-chart".to_owned(),
                        target: ChartTarget::Bar { category_index: 3 },
                        part: None,
                    },
                },
                style: EmphasisStyle::Box,
                stroke_color: Some("#dc2626".to_owned()),
                stroke_width: 2.0,
                fill_color: None,
                fill_blend: EmphasisFillBlend::Auto,
                padding: 4.0,
                radius: 4.0,
                progress: 1.0,
                opacity: 1.0,
            }],
            spotlight: Some(SpotlightSpec {
                cutouts: vec![
                    SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Node {
                                id: "rev-chart".to_owned(),
                            },
                        },
                        padding: 4.0,
                        radius: 6.0,
                        weight: 1.0,
                    },
                    SpotlightCutout {
                        region: EmphasisBoxRegion::Rect {
                            x: 20.0,
                            y: 16.0,
                            width: 240.0,
                            height: 36.0,
                        },
                        padding: 2.0,
                        radius: 4.0,
                        weight: 0.5,
                    },
                ],
                dim_opacity: 0.25,
                opacity: 1.0,
            }),
            camera: None,
        };
        let state_json = serde_json::to_string(&frame_state)?;
        let anim_frame = session.render_frame(&p1, Some(&frame_state))?;
        let anim_png = session.render_png(&p1, Some(&frame_state))?;
        fs::write(dir.join("frame_state.json"), &state_json)?;
        fs::write(
            dir.join("anim_frame_size.json"),
            format!(
                r#"{{"width":{},"height":{}}}"#,
                anim_frame.width(),
                anim_frame.height()
            ),
        )?;
        fs::write(dir.join("anim_frame.rgba"), anim_frame.pixels())?;
        fs::write(dir.join("anim_frame.png"), &anim_png)?;

        let fade_spec = TransitionSpec {
            kind: TransitionKind::Fade {},
            progress: 0.5,
            from_state: Some(FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "headline".to_owned(),
                    },
                    opacity: Some(0.8),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                emphasis_boxes: Vec::new(),
                spotlight: None,
                camera: None,
            }),
            to_state: Some(FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "summary-card".to_owned(),
                    },
                    opacity: Some(0.9),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                emphasis_boxes: Vec::new(),
                spotlight: None,
                camera: None,
            }),
        };
        let fade_json = serde_json::to_string(&fade_spec)?;
        let fade_frame = session.render_transition(&p1, &p2, &fade_spec)?;
        let fade_png = session.render_transition_png(&p1, &p2, &fade_spec)?;
        fs::write(dir.join("transition_fade.json"), &fade_json)?;
        fs::write(dir.join("transition_fade.rgba"), fade_frame.pixels())?;
        fs::write(dir.join("transition_fade.png"), &fade_png)?;

        let slide_spec = TransitionSpec {
            kind: TransitionKind::Slide {
                direction: SlideDirection::Left,
            },
            progress: 0.5,
            from_state: None,
            to_state: None,
        };
        let slide_json = serde_json::to_string(&slide_spec)?;
        let slide_frame = session.render_transition(&p1, &p2, &slide_spec)?;
        let slide_png = session.render_transition_png(&p1, &p2, &slide_spec)?;
        fs::write(dir.join("transition_slide.json"), &slide_json)?;
        fs::write(dir.join("transition_slide.rgba"), slide_frame.pixels())?;
        fs::write(dir.join("transition_slide.png"), &slide_png)?;

        let camera_state = FrameState {
            overrides: Vec::new(),
            emphasis_boxes: vec![EmphasisBox {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Chart {
                        id: "rev-chart".to_owned(),
                        target: ChartTarget::Bar { category_index: 3 },
                        part: None,
                    },
                },
                style: EmphasisStyle::Box,
                stroke_color: Some("#dc2626".to_owned()),
                stroke_width: 2.0,
                fill_color: None,
                fill_blend: EmphasisFillBlend::Auto,
                padding: 4.0,
                radius: 4.0,
                progress: 1.0,
                opacity: 1.0,
            }],
            spotlight: Some(SpotlightSpec {
                cutouts: vec![SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "rev-chart".to_owned(),
                        },
                    },
                    padding: 4.0,
                    radius: 4.0,
                    weight: 1.0,
                }],
                dim_opacity: 0.25,
                opacity: 1.0,
            }),
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: 240.0,
                    y: 40.0,
                    width: 320.0,
                    height: 180.0,
                },
            }),
        };
        let camera_state_json = serde_json::to_string(&camera_state)?;
        let camera_frame = session.render_frame(&p1, Some(&camera_state))?;
        let camera_png = session.render_png(&p1, Some(&camera_state))?;
        fs::write(dir.join("camera_state.json"), &camera_state_json)?;
        fs::write(dir.join("camera_frame.rgba"), camera_frame.pixels())?;
        fs::write(dir.join("camera_frame.png"), &camera_png)?;

        let cam_fade_spec = TransitionSpec {
            kind: TransitionKind::Fade {},
            progress: 0.4,
            from_state: Some(camera_state),
            to_state: None,
        };
        let cam_fade_json = serde_json::to_string(&cam_fade_spec)?;
        let cam_fade_frame = session.render_transition(&p1, &p2, &cam_fade_spec)?;
        let cam_fade_png = session.render_transition_png(&p1, &p2, &cam_fade_spec)?;
        fs::write(dir.join("transition_camera_fade.json"), &cam_fade_json)?;
        fs::write(
            dir.join("transition_camera_fade.rgba"),
            cam_fade_frame.pixels(),
        )?;
        fs::write(dir.join("transition_camera_fade.png"), &cam_fade_png)?;
    }

    Ok(())
}

fn write_morph_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "morph-a",
                "fill": { "type": "solid", "color": "#f8fafc" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                            "node": {
                                "type": "box",
                                "width": 140.0,
                                "height": 28.0,
                                "fill": { "type": "solid", "color": "#cbd5e1" }
                            }
                        },
                        {
                            "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
                            "node": {
                                "type": "box",
                                "id": "frame",
                                "width": 180.0,
                                "height": 120.0,
                                "radius": 8.0,
                                "fill": { "type": "solid", "color": "#dbeafe" },
                                "stroke": {
                                    "top": { "weight": 8.0, "color": "#dc2626" },
                                    "right": { "weight": 8.0, "color": "#dc2626" },
                                    "bottom": { "weight": 8.0, "color": "#dc2626" },
                                    "left": { "weight": 8.0, "color": "#dc2626" }
                                },
                                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                                "child": {
                                    "type": "box",
                                    "id": "chip",
                                    "width": 64.0,
                                    "height": 40.0,
                                    "radius": 4.0,
                                    "fill": { "type": "solid", "color": "#2563eb" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 210.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
                            "node": {
                                "type": "box",
                                "id": "hero",
                                "width": 180.0,
                                "height": 84.0,
                                "radius": 6.0,
                                "fill": { "type": "solid", "color": "#16a34a" },
                                "padding": { "top": 12.0, "right": 14.0, "bottom": 12.0, "left": 14.0 },
                                "child": {
                                    "type": "text",
                                    "textStyle": "heading",
                                    "runs": [{ "type": "text", "text": "Phase A" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 230.0, "right": 0.0, "bottom": 0.0, "left": 260.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 44.0,
                                "radius": 6.0,
                                "fill": { "type": "solid", "color": "#f59e0b" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "morph-b",
                "fill": { "type": "solid", "color": "#0f172a" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 380.0 },
                            "node": {
                                "type": "box",
                                "id": "frame",
                                "width": 220.0,
                                "height": 140.0,
                                "radius": 8.0,
                                "fill": { "type": "solid", "color": "#1e293b" },
                                "stroke": {
                                    "top": { "weight": 8.0, "color": "#f97316" },
                                    "right": { "weight": 8.0, "color": "#f97316" },
                                    "bottom": { "weight": 8.0, "color": "#f97316" },
                                    "left": { "weight": 8.0, "color": "#f97316" }
                                },
                                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                                "child": {
                                    "type": "box",
                                    "id": "chip",
                                    "width": 84.0,
                                    "height": 48.0,
                                    "radius": 4.0,
                                    "fill": { "type": "solid", "color": "#38bdf8" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 210.0, "right": 0.0, "bottom": 0.0, "left": 400.0 },
                            "node": {
                                "type": "box",
                                "id": "hero",
                                "width": 200.0,
                                "height": 92.0,
                                "radius": 6.0,
                                "fill": { "type": "solid", "color": "#10b981" },
                                "padding": { "top": 12.0, "right": 14.0, "bottom": 12.0, "left": 14.0 },
                                "child": {
                                    "type": "text",
                                    "textStyle": "heading",
                                    "runs": [{ "type": "text", "text": "Phase B" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 230.0, "right": 0.0, "bottom": 0.0, "left": 260.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 44.0,
                                "radius": 6.0,
                                "fill": { "type": "solid", "color": "#eab308" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "no-match-a",
                "fill": { "type": "solid", "color": "#f1f5f9" },
                "root": {
                    "type": "box",
                    "padding": { "top": 40.0, "right": 40.0, "bottom": 40.0, "left": 40.0 },
                    "child": {
                        "type": "box",
                        "width": 220.0,
                        "height": 140.0,
                        "fill": { "type": "solid", "color": "#dc2626" }
                    }
                }
            },
            {
                "type": "page",
                "id": "no-match-b",
                "fill": { "type": "solid", "color": "#e2e8f0" },
                "root": {
                    "type": "box",
                    "padding": { "top": 80.0, "right": 40.0, "bottom": 40.0, "left": 240.0 },
                    "child": {
                        "type": "box",
                        "width": 220.0,
                        "height": 140.0,
                        "fill": { "type": "solid", "color": "#2563eb" }
                    }
                }
            }
        ]
    });

    let spec_json = serde_json::to_string(&spec)?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;
    if !compiled.diagnostics().is_empty() {
        return Err(format!(
            "morph fixture produced diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }
    fs::write(dir.join("spec.json"), &spec_json)?;

    #[cfg(feature = "raster")]
    {
        let p_a = PageSelector::Id("morph-a".to_owned());
        let p_b = PageSelector::Id("morph-b".to_owned());
        let p_nm_a = PageSelector::Id("no-match-a".to_owned());
        let p_nm_b = PageSelector::Id("no-match-b".to_owned());
        let mut session = compiled.raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 640,
                height: 360,
            },
        })?;

        let basic_spec = TransitionSpec {
            kind: TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: Vec::new(),
            },
            progress: 0.5,
            from_state: Some(FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "chip".to_owned(),
                    },
                    opacity: None,
                    transform: Some(Transform2D {
                        translate_x: -24.0,
                        translate_y: -16.0,
                        ..Default::default()
                    }),
                    wipe: None,
                    stroke_reveal: None,
                }],
                emphasis_boxes: Vec::new(),
                spotlight: None,
                camera: None,
            }),
            to_state: Some(FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::Node {
                        id: "chip".to_owned(),
                    },
                    opacity: None,
                    transform: Some(Transform2D {
                        translate_x: -24.0,
                        translate_y: -16.0,
                        ..Default::default()
                    }),
                    wipe: None,
                    stroke_reveal: None,
                }],
                emphasis_boxes: Vec::new(),
                spotlight: None,
                camera: None,
            }),
        };
        let basic_json = serde_json::to_string(&basic_spec)?;
        let basic_frame = session.render_transition(&p_a, &p_b, &basic_spec)?;
        let basic_png = session.render_transition_png(&p_a, &p_b, &basic_spec)?;
        fs::write(dir.join("morph_basic.json"), &basic_json)?;
        fs::write(dir.join("morph_basic.rgba"), basic_frame.pixels())?;
        fs::write(dir.join("morph_basic.png"), &basic_png)?;

        let cam_spec = TransitionSpec {
            kind: TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: Vec::new(),
            },
            progress: 0.4,
            from_state: Some(FrameState {
                overrides: Vec::new(),
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "hero".to_owned(),
                        },
                    },
                    style: EmphasisStyle::Wash,
                    stroke_color: None,
                    stroke_width: 0.0,
                    fill_color: Some("#f59e0b80".to_owned()),
                    fill_blend: EmphasisFillBlend::Auto,
                    padding: 4.0,
                    radius: 4.0,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Node {
                                id: "frame".to_owned(),
                            },
                        },
                        padding: 6.0,
                        radius: 8.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.3,
                    opacity: 1.0,
                }),
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 20.0,
                        y: 40.0,
                        width: 320.0,
                        height: 180.0,
                    },
                }),
            }),
            to_state: Some(FrameState {
                overrides: Vec::new(),
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "hero".to_owned(),
                        },
                    },
                    style: EmphasisStyle::Wash,
                    stroke_color: None,
                    stroke_width: 0.0,
                    fill_color: Some("#f59e0b80".to_owned()),
                    fill_blend: EmphasisFillBlend::Auto,
                    padding: 4.0,
                    radius: 4.0,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                spotlight: None,
                camera: None,
            }),
        };
        let cam_json = serde_json::to_string(&cam_spec)?;
        let cam_frame = session.render_transition(&p_a, &p_b, &cam_spec)?;
        let cam_png = session.render_transition_png(&p_a, &p_b, &cam_spec)?;
        fs::write(dir.join("morph_camera.json"), &cam_json)?;
        fs::write(dir.join("morph_camera.rgba"), cam_frame.pixels())?;
        fs::write(dir.join("morph_camera.png"), &cam_png)?;

        let zero_match_spec = TransitionSpec {
            kind: TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: Vec::new(),
            },
            progress: 0.5,
            from_state: None,
            to_state: None,
        };
        let fade_ref_spec = TransitionSpec {
            kind: TransitionKind::Fade {},
            progress: 0.5,
            from_state: None,
            to_state: None,
        };
        let zero_match_frame = session.render_transition(&p_nm_a, &p_nm_b, &zero_match_spec)?;
        let fade_ref_frame = session.render_transition(&p_nm_a, &p_nm_b, &fade_ref_spec)?;
        if zero_match_frame != fade_ref_frame {
            return Err("morph fixture zero-match fallback must match Fade byte-for-byte".into());
        }
        let zero_match_json = serde_json::to_string(&zero_match_spec)?;
        let zero_match_png = session.render_transition_png(&p_nm_a, &p_nm_b, &zero_match_spec)?;
        fs::write(dir.join("morph_zero_match.json"), &zero_match_json)?;
        fs::write(dir.join("morph_zero_match.rgba"), zero_match_frame.pixels())?;
        fs::write(dir.join("morph_zero_match.png"), &zero_match_png)?;
    }

    Ok(())
}

#[cfg(all(feature = "raster", feature = "svg"))]
fn write_morph_vector_fixture(
    dir: &Path,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let mut themes = standard_themes();
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        if let Some(f) = light.get_mut("fonts").and_then(Value::as_object_mut) {
            f.insert("serif".to_owned(), json!(["Newsreader"]));
        }
        if let Some(ts) = light.get_mut("textStyles").and_then(Value::as_object_mut) {
            ts.insert(
                "serifSmall".to_owned(),
                json!({
                    "fontRole": "serif",
                    "size": 14.0,
                    "weight": 400,
                    "leading": 18.0,
                    "color": "ink"
                }),
            );
            ts.insert(
                "serifLarge".to_owned(),
                json!({
                    "fontRole": "serif",
                    "size": 30.0,
                    "weight": 700,
                    "leading": 36.0,
                    "color": "accent"
                }),
            );
            ts.insert(
                "linkA".to_owned(),
                json!({
                    "fontRole": "sans",
                    "size": 14.0,
                    "weight": 400,
                    "leading": 18.0,
                    "color": "#dc2626",
                    "linkColor": "#dc2626",
                    "linkUnderline": true
                }),
            );
            ts.insert(
                "linkB".to_owned(),
                json!({
                    "fontRole": "sans",
                    "size": 14.0,
                    "weight": 400,
                    "leading": 22.0,
                    "color": "#2563eb",
                    "linkColor": "#2563eb",
                    "linkUnderline": true
                }),
            );
        }
    }

    let page_a = json!({
        "type": "page",
        "id": "vec-a",
        "fill": { "type": "solid", "color": "#f8fafc" },
        "root": {
            "type": "layer",
            "children": [
                // VectorBox (rounded clip: true card with uniform stroke) enclosing raster VectorImage (Cover -> Contain).
                {
                    "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                    "node": {
                        "type": "box",
                        "id": "clip-card",
                        "width": 140.0,
                        "height": 120.0,
                        "radius": 20.0,
                        "clip": true,
                        "fill": {
                            "type": "linearGradient",
                            "start": { "x": 0.0, "y": 0.0 },
                            "end": { "x": 1.0, "y": 1.0 },
                            "stops": [
                                { "offset": 0.0, "color": "#dbeafe" },
                                { "offset": 1.0, "color": "#bfdbfe" }
                            ]
                        },
                        "stroke": {
                            "top": { "weight": 4.0, "color": "#dc2626" },
                            "right": { "weight": 4.0, "color": "#dc2626" },
                            "bottom": { "weight": 4.0, "color": "#dc2626" },
                            "left": { "weight": 4.0, "color": "#dc2626" }
                        },
                        "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "image",
                            "id": "raster-photo",
                            "key": "photo_png",
                            "fit": "cover"
                        }
                    }
                },
                // VectorBox with PerSide strokes (radius == 0).
                {
                    "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 350.0 },
                    "node": {
                        "type": "box",
                        "id": "perside-box",
                        "width": 96.0,
                        "height": 64.0,
                        "fill": { "type": "solid", "color": "#fef3c7" },
                        "stroke": {
                            "top": { "weight": 4.0, "color": "#dc2626" },
                            "left": { "weight": 4.0, "color": "#dc2626" }
                        }
                    }
                },
                // Whole-SVG VectorImage (Contain -> Cover).
                {
                    "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
                    "node": {
                        "type": "box",
                        "width": 120.0,
                        "height": 90.0,
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "image",
                            "id": "svg-graphic",
                            "key": "diagram_svg",
                            "fit": "contain"
                        }
                    }
                },
                // VectorTextDirect with wrapped multi-word link_spans.
                {
                    "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 24.0 },
                    "node": {
                        "type": "box",
                        "width": 72.0,
                        "height": 64.0,
                        "align": "stretch",
                        "child": {
                            "type": "text",
                            "id": "direct-link",
                            "textStyle": "linkA",
                            "align": "start",
                            "runs": [{
                                "type": "link",
                                "href": "https://example.com",
                                "runs": [{ "type": "text", "text": "Go      Next" }]
                            }]
                        }
                    }
                },
                // VectorTextCrossFade with Newsreader opsz size + weight change.
                {
                    "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
                    "node": {
                        "type": "box",
                        "width": 260.0,
                        "height": 48.0,
                        "align": "stretch",
                        "child": {
                            "type": "text",
                            "id": "opsz-title",
                            "textStyle": "serifSmall",
                            "align": "start",
                            "runs": [{ "type": "text", "text": "FY25 Baseline" }]
                        }
                    }
                },
                // VectorRule with arrowheads rotating Horizontal -> Vertical.
                {
                    "inset": { "top": 270.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
                    "node": {
                        "type": "box",
                        "width": 160.0,
                        "height": 28.0,
                        "align": "stretch",
                        "valign": "center",
                        "child": {
                            "type": "rule",
                            "id": "arrow-rule",
                            "direction": "horizontal",
                            "weight": 2.0,
                            "color": "#dc2626",
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    }
                }
            ]
        }
    });

    let page_b = json!({
        "type": "page",
        "id": "vec-b",
        "fill": { "type": "solid", "color": "#f1f5f9" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 400.0 },
                    "node": {
                        "type": "box",
                        "id": "clip-card",
                        "width": 200.0,
                        "height": 140.0,
                        "radius": 6.0,
                        "clip": true,
                        "fill": { "type": "solid", "color": "#e0e7ff" },
                        "stroke": {
                            "top": { "weight": 6.0, "color": "#2563eb" },
                            "right": { "weight": 6.0, "color": "#2563eb" },
                            "bottom": { "weight": 6.0, "color": "#2563eb" },
                            "left": { "weight": 6.0, "color": "#2563eb" }
                        },
                        "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "image",
                            "id": "raster-photo",
                            "key": "photo_png",
                            "fit": "contain"
                        }
                    }
                },
                {
                    "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 24.0 },
                    "node": {
                        "type": "box",
                        "id": "perside-box",
                        "width": 120.0,
                        "height": 72.0,
                        "fill": { "type": "solid", "color": "#dcfce7" },
                        "stroke": {
                            "top": { "weight": 6.0, "color": "#2563eb" },
                            "right": { "weight": 4.0, "color": "#2563eb" },
                            "bottom": { "weight": 4.0, "color": "#2563eb" }
                        }
                    }
                },
                {
                    "inset": { "top": 200.0, "right": 0.0, "bottom": 0.0, "left": 440.0 },
                    "node": {
                        "type": "box",
                        "width": 160.0,
                        "height": 120.0,
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "image",
                            "id": "svg-graphic",
                            "key": "diagram_svg",
                            "fit": "cover"
                        }
                    }
                },
                {
                    "inset": { "top": 200.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
                    "node": {
                        "type": "box",
                        "width": 72.0,
                        "height": 64.0,
                        "align": "stretch",
                        "child": {
                            "type": "text",
                            "id": "direct-link",
                            "textStyle": "linkB",
                            "align": "end",
                            "runs": [{
                                "type": "link",
                                "href": "https://example.com",
                                "runs": [{ "type": "text", "text": "Go      Next" }]
                            }]
                        }
                    }
                },
                {
                    "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
                    "node": {
                        "type": "box",
                        "width": 280.0,
                        "height": 54.0,
                        "align": "stretch",
                        "child": {
                            "type": "text",
                            "id": "opsz-title",
                            "textStyle": "serifLarge",
                            "align": "start",
                            "runs": [{ "type": "text", "text": "FY26 Target" }]
                        }
                    }
                },
                {
                    "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 280.0 },
                    "node": {
                        "type": "box",
                        "width": 28.0,
                        "height": 180.0,
                        "align": "center",
                        "valign": "stretch",
                        "child": {
                            "type": "rule",
                            "id": "arrow-rule",
                            "direction": "vertical",
                            "weight": 6.0,
                            "color": "#2563eb",
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [page_a, page_b]
    });
    let spec_json = serde_json::to_string(&spec)?;
    let compiled = compile(&spec_json, fonts, images)?;
    if !compiled.diagnostics().is_empty() {
        return Err(format!(
            "morph_vector fixture produced diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }
    fs::write(dir.join("spec.json"), &spec_json)?;

    let p_a = PageSelector::Id("vec-a".to_owned());
    let p_b = PageSelector::Id("vec-b".to_owned());
    let mut session = compiled.raster_session(&RasterOptions {
        size: RasterSize::Canvas {
            width: 640,
            height: 360,
        },
    })?;

    let vec_spec = TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress: 0.5,
        from_state: None,
        to_state: None,
    };
    let vec_json = serde_json::to_string(&vec_spec)?;
    let vec_frame = session.render_transition(&p_a, &p_b, &vec_spec)?;
    let vec_png = session.render_transition_png(&p_a, &p_b, &vec_spec)?;
    fs::write(dir.join("morph_vector.json"), &vec_json)?;
    fs::write(dir.join("morph_vector.rgba"), vec_frame.pixels())?;
    fs::write(dir.join("morph_vector.png"), &vec_png)?;
    Ok(())
}

#[cfg(feature = "raster")]
fn write_morph_chart_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let mut themes = standard_themes();
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#16a34a", "#f59e0b", "#dc2626"],
        "actualColor": "#2563eb",
        "forecastColor": "#93c5fd",
        "positiveColor": "#16a34a",
        "negativeColor": "#dc2626",
        "mutedBarColor": "#94a3b8",
        "axisColor": "#111827",
        "gridColor": "#e2e8f0",
        "labelColor": "#111827",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f1f5f9",
        "referenceLineColor": "#dc2626",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 120.0, "shortHeight": 80.0 },
        "minPlotSize": { "width": 50.0, "height": 30.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        light.insert("chart".to_owned(), chart_theme);
    }

    let chart_a = json!({
        "type": "page",
        "id": "chart-a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "rank-bars",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Alpha", "Beta", "Gamma"],
                                "values": [90.0, 45.0, 25.0],
                                "actualColor": "#94a3b8",
                                "actualLabel": "Rev",
                                "highlights": [{ "indices": [0], "color": "#dc2626" }],
                                "yLim": [0.0, 140.0],
                                "legendLoc": "upperRight",
                                "marks": [{
                                    "type": "referenceLine",
                                    "value": 30.0,
                                    "color": "#dc2626",
                                    "lineStyle": "solid"
                                }]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "trend-lines",
                            "spec": {
                                "type": "multiScenarioLines",
                                "interpolation": "smooth",
                                "categories": ["Q1", "Q2", "Q3", "Q4"],
                                "series": [
                                    {
                                        "name": "Base",
                                        "values": [35.0, 50.0, 62.0, 78.0],
                                        "color": "#2563eb",
                                        "emphasis": "primary",
                                        "lineStyle": "solid",
                                        "marker": "circle"
                                    },
                                    {
                                        "name": "Downside",
                                        "values": [25.0, 40.0, 48.0, 55.0],
                                        "color": "#dc2626",
                                        "emphasis": "muted",
                                        "lineStyle": "solid",
                                        "marker": "circle"
                                    }
                                ],
                                "yLim": [0.0, 100.0],
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "grp-stk",
                            "spec": {
                                "type": "groupedBars",
                                "categories": ["FY25", "FY26"],
                                "series": [
                                    { "name": "Core", "values": [40.0, 35.0], "color": "#2563eb" },
                                    { "name": "Cloud", "values": [30.0, 45.0], "color": "#16a34a" }
                                ],
                                "yLim": [0.0, 100.0],
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "pie-donut",
                            "spec": {
                                "type": "pie",
                                "slices": [
                                    { "label": "NA", "value": 50.0, "color": "#2563eb" },
                                    { "label": "EU", "value": 30.0, "color": "#16a34a" },
                                    { "label": "APAC", "value": 20.0, "color": "#f59e0b" }
                                ],
                                "sliceLabels": "none",
                                "legendLoc": "none"
                            }
                        }
                    }
                }
            ]
        }
    });

    let chart_b = json!({
        "type": "page",
        "id": "chart-b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "rank-bars",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Gamma", "Beta", "Alpha"],
                                "values": [25.0, 45.0, 90.0],
                                "actualColor": "#94a3b8",
                                "actualLabel": "Rev",
                                "highlights": [{ "indices": [2], "color": "#2563eb" }],
                                "yLim": [0.0, 140.0],
                                "legendLoc": "upperRight",
                                "marks": [{
                                    "type": "referenceLine",
                                    "value": 85.0,
                                    "color": "#dc2626",
                                    "lineStyle": "dashed"
                                }]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "trend-lines",
                            "spec": {
                                "type": "multiScenarioLines",
                                "interpolation": "smooth",
                                "categories": ["Q1", "Q2", "Q3", "Q4", "Q5"],
                                "series": [
                                    {
                                        "name": "Base",
                                        "values": [30.0, 45.0, 60.0, 75.0, 90.0],
                                        "color": "#2563eb",
                                        "emphasis": "primary",
                                        "lineStyle": "dashed",
                                        "marker": "circle"
                                    },
                                    {
                                        "name": "Downside",
                                        "values": [20.0, 32.0, 44.0, 50.0, 58.0],
                                        "color": "#dc2626",
                                        "emphasis": "muted",
                                        "lineStyle": "solid",
                                        "marker": "circle"
                                    }
                                ],
                                "yLim": [0.0, 100.0],
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "grp-stk",
                            "spec": {
                                "type": "stackedTimelineBars",
                                "categories": ["FY25", "FY26"],
                                "series": [
                                    { "name": "Core", "values": [40.0, 35.0], "color": "#2563eb" },
                                    { "name": "Cloud", "values": [30.0, 45.0], "color": "#16a34a" }
                                ],
                                "yLim": [0.0, 100.0],
                                "showTotals": true,
                                "endLabels": "nameAndValue",
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "pie-donut",
                            "spec": {
                                "type": "donut",
                                "innerRadiusRatio": 0.56,
                                "centerValue": "$100M",
                                "centerLabel": "ARR",
                                "slices": [
                                    { "label": "NA", "value": 45.0, "color": "#2563eb" },
                                    { "label": "EU", "value": 35.0, "color": "#16a34a" },
                                    { "label": "APAC", "value": 20.0, "color": "#f59e0b" }
                                ],
                                "sliceLabels": "none",
                                "legendLoc": "none"
                            }
                        }
                    }
                }
            ]
        }
    });

    let chart_c = json!({
        "type": "page",
        "id": "chart-c",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "bar-lol",
                            "spec": {
                                "type": "timelineBars",
                                "style": "bar",
                                "categories": ["A", "B", "C"],
                                "values": [70.0, 45.0, 85.0],
                                "actualColor": "#dc2626",
                                "yLim": [0.0, 100.0]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "area-wipe",
                            "spec": {
                                "type": "stackedArea",
                                "categories": ["2023", "2024", "2025"],
                                "series": [
                                    { "name": "Core", "values": [35.0, 45.0, 55.0], "color": "#2563eb" },
                                    { "name": "AI", "values": [15.0, 25.0, 35.0], "color": "#16a34a" }
                                ],
                                "yLim": [0.0, 100.0],
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 336.0,
                        "child": {
                            "type": "chart",
                            "id": "flow-sankey",
                            "spec": {
                                "type": "sankey",
                                "stages": [
                                    { "nodes": [{ "id": "rev", "label": "Revenue", "color": "#2563eb" }] },
                                    {
                                        "nodes": [
                                            { "id": "cogs", "label": "COGS", "color": "#dc2626" },
                                            { "id": "gp", "label": "Gross Profit", "color": "#16a34a" }
                                        ]
                                    }
                                ],
                                "links": [
                                    { "source": "rev", "target": "cogs", "value": 40.0 },
                                    { "source": "rev", "target": "gp", "value": 60.0 }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let chart_d = json!({
        "type": "page",
        "id": "chart-d",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "bar-lol",
                            "spec": {
                                "type": "timelineBars",
                                "style": "lollipop",
                                "categories": ["A", "B", "C"],
                                "values": [70.0, 45.0, 85.0],
                                "actualColor": "#2563eb",
                                "yLim": [0.0, 100.0]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "area-wipe",
                            "spec": {
                                "type": "stackedArea",
                                "categories": ["2023", "2024", "2025", "2026"],
                                "series": [
                                    { "name": "Core", "values": [30.0, 42.0, 52.0, 62.0], "color": "#2563eb" },
                                    { "name": "AI", "values": [12.0, 22.0, 30.0, 35.0], "color": "#16a34a" }
                                ],
                                "yLim": [0.0, 100.0],
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 336.0,
                        "child": {
                            "type": "chart",
                            "id": "flow-sankey",
                            "spec": {
                                "type": "sankey",
                                "stages": [
                                    { "nodes": [{ "id": "rev", "label": "Revenue", "color": "#2563eb" }] },
                                    {
                                        "nodes": [
                                            { "id": "cogs", "label": "COGS", "color": "#dc2626" },
                                            { "id": "gp", "label": "Gross Profit", "color": "#16a34a" }
                                        ]
                                    }
                                ],
                                "links": [
                                    { "source": "rev", "target": "cogs", "value": 25.0 },
                                    { "source": "rev", "target": "gp", "value": 75.0 }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [chart_a, chart_b, chart_c, chart_d]
    });
    let spec_json = serde_json::to_string(&spec)?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;
    if !compiled.diagnostics().is_empty() {
        return Err(format!(
            "morph_chart fixture produced diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }
    fs::write(dir.join("spec.json"), &spec_json)?;

    let mut session = compiled.raster_session(&RasterOptions {
        size: RasterSize::Canvas {
            width: 640,
            height: 360,
        },
    })?;

    // Case 1: semantic bar rank reorder + dimmed highlight + corner legend + smooth Solid->Dashed
    // lines + grouped->stacked bars + pie->donut.
    let sem_spec = TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress: 0.5,
        from_state: Some(FrameState {
            overrides: vec![
                TargetOverride {
                    target: FrameTarget::ChartRole {
                        id: "rank-bars".to_owned(),
                        role: ChartRole::Data,
                    },
                    opacity: Some(0.25),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
                TargetOverride {
                    target: FrameTarget::Chart {
                        id: "rank-bars".to_owned(),
                        target: ChartTarget::Bar { category_index: 0 },
                        part: None,
                    },
                    opacity: Some(1.0),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
            ],
            emphasis_boxes: Vec::new(),
            spotlight: None,
            camera: None,
        }),
        to_state: None,
    };
    let sem_json = serde_json::to_string(&sem_spec)?;
    let pa = PageSelector::Id("chart-a".to_owned());
    let pb = PageSelector::Id("chart-b".to_owned());
    let sem_frame = session.render_transition(&pa, &pb, &sem_spec)?;
    let sem_png = session.render_transition_png(&pa, &pb, &sem_spec)?;
    fs::write(dir.join("morph_chart_semantic.json"), &sem_json)?;
    fs::write(dir.join("morph_chart_semantic.rgba"), sem_frame.pixels())?;
    fs::write(dir.join("morph_chart_semantic.png"), &sem_png)?;

    // Case 2: bar->lollipop cross-kind centroid crossfade + stackedArea beat-0 wipe:0 +
    // sankey cubic Bezier flow morph with virtual SankeyStage opacity override.
    let cross_spec = TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress: 0.5,
        from_state: Some(FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::Chart {
                    id: "flow-sankey".to_owned(),
                    target: ChartTarget::SankeyStage { stage_index: 1 },
                    part: None,
                },
                opacity: Some(0.3),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            }],
            emphasis_boxes: Vec::new(),
            spotlight: None,
            camera: None,
        }),
        to_state: Some(FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "area-wipe".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: None,
                transform: None,
                wipe: Some(WipeReveal {
                    progress: 0.0,
                    bounds: WipeBounds::PlotBox,
                }),
                stroke_reveal: None,
            }],
            emphasis_boxes: Vec::new(),
            spotlight: None,
            camera: None,
        }),
    };
    let cross_json = serde_json::to_string(&cross_spec)?;
    let pc = PageSelector::Id("chart-c".to_owned());
    let pd = PageSelector::Id("chart-d".to_owned());
    let cross_frame = session.render_transition(&pc, &pd, &cross_spec)?;
    let cross_png = session.render_transition_png(&pc, &pd, &cross_spec)?;
    fs::write(dir.join("morph_chart_cross_sankey.json"), &cross_json)?;
    fs::write(
        dir.join("morph_chart_cross_sankey.rgba"),
        cross_frame.pixels(),
    )?;
    fs::write(dir.join("morph_chart_cross_sankey.png"), &cross_png)?;

    Ok(())
}

#[cfg(feature = "raster")]
fn write_morph_contour_diagram_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let mut themes = standard_themes();
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#16a34a", "#f59e0b", "#dc2626"],
        "actualColor": "#2563eb",
        "forecastColor": "#93c5fd",
        "positiveColor": "#16a34a",
        "negativeColor": "#dc2626",
        "mutedBarColor": "#94a3b8",
        "axisColor": "#111827",
        "gridColor": "#e2e8f0",
        "labelColor": "#111827",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f1f5f9",
        "referenceLineColor": "#dc2626",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 120.0, "shortHeight": 80.0 },
        "minPlotSize": { "width": 50.0, "height": 30.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        light.insert("chart".to_owned(), chart_theme);
    }

    let diag_box = |x: f64, y: f64, w: f64, h: f64, fill: &str, anchor: &str| {
        json!({
            "inset": { "top": y, "right": 0.0, "bottom": 0.0, "left": x },
            "node": {
                "type": "box",
                "anchor": anchor,
                "width": w,
                "height": h,
                "radius": 4.0,
                "fill": { "type": "solid", "color": fill }
            }
        })
    };
    let label_pill = |text: &str, fill: &str| {
        json!({
            "type": "box",
            "width": 32.0,
            "height": 14.0,
            "radius": 3.0,
            "fill": { "type": "solid", "color": fill },
            "align": "center",
            "valign": "center",
            "child": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": text }]
            }
        })
    };

    let page_a = json!({
        "type": "page",
        "id": "cd-a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 196.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "bar-pie",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["NA", "EU"],
                                "values": [70.0, 40.0],
                                "actualColor": "#dc2626",
                                "yLim": [0.0, 100.0],
                                "showValues": false
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                    "node": {
                        "type": "box",
                        "width": 196.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "bar-lol",
                            "spec": {
                                "type": "timelineBars",
                                "style": "bar",
                                "categories": ["Q1", "Q2"],
                                "values": [80.0, 50.0],
                                "actualColor": "#dc2626",
                                "yLim": [0.0, 100.0],
                                "showValues": false
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 428.0 },
                    "node": {
                        "type": "box",
                        "width": 200.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "hollow-d",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Core"],
                                "values": [80.0],
                                "actualColor": "#dc2626",
                                "yLim": [0.0, 100.0],
                                "showValues": false
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 184.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 616.0,
                        "height": 164.0,
                        "child": {
                            "type": "diagram",
                            "id": "arch-diag",
                            "child": {
                                "type": "layer",
                                "children": [
                                    diag_box(16.0, 18.0, 64.0, 28.0, "#2563eb", "src"),
                                    diag_box(116.0, 110.0, 64.0, 28.0, "#16a34a", "dst"),
                                    diag_box(340.0, 14.0, 72.0, 26.0, "#0f172a", "hub"),
                                    diag_box(220.0, 118.0, 56.0, 26.0, "#f59e0b", "b-exit"),
                                    diag_box(348.0, 118.0, 56.0, 26.0, "#2563eb", "b1"),
                                    diag_box(460.0, 118.0, 56.0, 26.0, "#16a34a", "b2")
                                ]
                            },
                            "connectors": [
                                {
                                    "type": "edge",
                                    "from": { "anchor": "src", "side": "right" },
                                    "to": { "anchor": "dst", "side": "left" },
                                    "route": { "type": "straight" },
                                    "stroke": { "weight": 3.0, "color": "#dc2626" },
                                    "endArrow": "triangle",
                                    "labels": [{
                                        "at": 0.5,
                                        "node": label_pill("API", "#fef08a")
                                    }]
                                },
                                {
                                    "type": "bus",
                                    "from": { "anchor": "hub", "side": "bottom" },
                                    "bend": { "type": "offset", "value": 34.0 },
                                    "branches": [
                                        { "to": { "anchor": "b-exit", "side": "top" } },
                                        {
                                            "to": { "anchor": "b1", "side": "top" },
                                            "labels": [{
                                                "at": 0.5,
                                                "node": label_pill("S1", "#dbeafe")
                                            }]
                                        },
                                        { "to": { "anchor": "b2", "side": "top" } }
                                    ],
                                    "stroke": { "weight": 3.0, "color": "#2563eb" },
                                    "endArrow": "triangle"
                                }
                            ]
                        }
                    }
                }
            ]
        }
    });

    let page_b = json!({
        "type": "page",
        "id": "cd-b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 196.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "bar-pie",
                            "spec": {
                                "type": "pie",
                                "slices": [
                                    { "label": "NA", "value": 64.0, "color": "#2563eb" },
                                    { "label": "EU", "value": 36.0, "color": "#16a34a" }
                                ],
                                "sliceLabels": "none",
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                    "node": {
                        "type": "box",
                        "width": 196.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "bar-lol",
                            "spec": {
                                "type": "timelineBars",
                                "style": "lollipop",
                                "categories": ["Q1", "Q2"],
                                "values": [80.0, 50.0],
                                "actualColor": "#2563eb",
                                "yLim": [0.0, 100.0],
                                "showValues": false
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 428.0 },
                    "node": {
                        "type": "box",
                        "width": 200.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "hollow-d",
                            "spec": {
                                "type": "donut",
                                "innerRadiusRatio": 0.55,
                                "slices": [{ "label": "Core", "value": 100.0, "color": "#2563eb" }],
                                "sliceLabels": "none",
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 184.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 616.0,
                        "height": 164.0,
                        "child": {
                            "type": "diagram",
                            "id": "arch-diag",
                            "child": {
                                "type": "layer",
                                "children": [
                                    diag_box(16.0, 14.0, 64.0, 28.0, "#1d4ed8", "src"),
                                    diag_box(126.0, 114.0, 64.0, 28.0, "#15803d", "dst"),
                                    diag_box(360.0, 14.0, 72.0, 26.0, "#0f172a", "hub"),
                                    diag_box(280.0, 118.0, 56.0, 26.0, "#2563eb", "b1"),
                                    diag_box(400.0, 118.0, 56.0, 26.0, "#16a34a", "b2"),
                                    diag_box(524.0, 118.0, 56.0, 26.0, "#9333ea", "b-enter")
                                ]
                            },
                            "connectors": [
                                {
                                    "type": "edge",
                                    "from": { "anchor": "src", "side": "right" },
                                    "to": { "anchor": "dst", "side": "left" },
                                    "route": { "type": "elbow", "bend": { "type": "offset", "value": 24.0 } },
                                    "stroke": { "weight": 3.0, "color": "#2563eb" },
                                    "endArrow": "triangle",
                                    "labels": [{
                                        "at": 0.5,
                                        "node": label_pill("API", "#bbf7d0")
                                    }]
                                },
                                {
                                    "type": "bus",
                                    "from": { "anchor": "hub", "side": "bottom" },
                                    "bend": { "type": "offset", "value": 46.0 },
                                    "branches": [
                                        {
                                            "to": { "anchor": "b1", "side": "top" },
                                            "labels": [{
                                                "at": 0.5,
                                                "node": label_pill("S1", "#dbeafe")
                                            }]
                                        },
                                        { "to": { "anchor": "b2", "side": "top" } },
                                        { "to": { "anchor": "b-enter", "side": "top" } }
                                    ],
                                    "stroke": { "weight": 3.0, "color": "#2563eb" },
                                    "endArrow": "triangle"
                                }
                            ]
                        }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [page_a, page_b]
    });
    let spec_json = serde_json::to_string(&spec)?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;
    if compiled.has_errors() {
        return Err(format!(
            "morph_contour_diagram fixture produced hard diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }
    fs::write(dir.join("spec.json"), &spec_json)?;

    let mut session = compiled.raster_session(&RasterOptions {
        size: RasterSize::Canvas {
            width: 640,
            height: 360,
        },
    })?;

    let trans_spec = TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress: 0.5,
        from_state: Some(FrameState {
            overrides: vec![
                TargetOverride {
                    target: FrameTarget::DiagramBusBranch {
                        id: "arch-diag".to_owned(),
                        connector_index: 1,
                        branch_index: 1,
                    },
                    opacity: Some(0.3),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
                TargetOverride {
                    target: FrameTarget::DiagramConnectorLabel {
                        id: "arch-diag".to_owned(),
                        connector_index: 0,
                        branch_index: None,
                        label_index: 0,
                    },
                    opacity: Some(0.6),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
            ],
            emphasis_boxes: Vec::new(),
            spotlight: None,
            camera: None,
        }),
        to_state: Some(FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::DiagramConnector {
                    id: "arch-diag".to_owned(),
                    index: 0,
                },
                opacity: None,
                transform: Some(Transform2D {
                    translate_x: 6.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            }],
            emphasis_boxes: Vec::new(),
            spotlight: None,
            camera: None,
        }),
    };
    let trans_json = serde_json::to_string(&trans_spec)?;
    let pa = PageSelector::Id("cd-a".to_owned());
    let pb = PageSelector::Id("cd-b".to_owned());
    let frame = session.render_transition(&pa, &pb, &trans_spec)?;
    let png = session.render_transition_png(&pa, &pb, &trans_spec)?;
    fs::write(dir.join("morph_contour_diagram.json"), &trans_json)?;
    fs::write(dir.join("morph_contour_diagram.rgba"), frame.pixels())?;
    fs::write(dir.join("morph_contour_diagram.png"), &png)?;

    Ok(())
}

#[cfg(feature = "raster")]
fn write_morph_pair_overrides_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let mut themes = standard_themes();
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#16a34a", "#f59e0b", "#dc2626"],
        "actualColor": "#2563eb",
        "forecastColor": "#93c5fd",
        "positiveColor": "#16a34a",
        "negativeColor": "#dc2626",
        "mutedBarColor": "#94a3b8",
        "axisColor": "#111827",
        "gridColor": "#e2e8f0",
        "labelColor": "#111827",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f1f5f9",
        "referenceLineColor": "#dc2626",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 120.0, "shortHeight": 80.0 },
        "minPlotSize": { "width": 50.0, "height": 30.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        light.insert("chart".to_owned(), chart_theme);
    }

    let anchor_box = |id: Option<&str>, anchor: &str, x: f64, y: f64, fill: &str| {
        let mut node = json!({
            "type": "box",
            "anchor": anchor,
            "width": 60.0,
            "height": 28.0,
            "radius": 4.0,
            "fill": { "type": "solid", "color": fill }
        });
        if let Some(eid) = id
            && let Some(obj) = node.as_object_mut()
        {
            obj.insert("id".to_owned(), json!(eid));
        }
        json!({
            "inset": { "top": y, "right": 0.0, "bottom": 0.0, "left": x },
            "node": node
        })
    };

    let page_a = json!({
        "type": "page",
        "id": "po-a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "id": "hdr",
                        "width": 616.0,
                        "height": 24.0,
                        "fill": { "type": "solid", "color": "#0f172a" },
                        "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Act I Header" }]
                        }
                    }
                },
                {
                    "inset": { "top": 44.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "id": "hero-card",
                        "width": 120.0,
                        "height": 110.0,
                        "radius": 8.0,
                        "fill": { "type": "solid", "color": "#dc2626" }
                    }
                },
                {
                    "inset": { "top": 44.0, "right": 0.0, "bottom": 0.0, "left": 152.0 },
                    "node": {
                        "type": "box",
                        "width": 220.0,
                        "height": 130.0,
                        "child": {
                            "type": "chart",
                            "id": "rev-2024",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [35.0, 60.0],
                                "actualColor": "#dc2626",
                                "yLim": [0.0, 100.0],
                                "showValues": false
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 184.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 616.0,
                        "height": 164.0,
                        "child": {
                            "type": "diagram",
                            "id": "arch-a",
                            "child": {
                                "type": "layer",
                                "children": [
                                    anchor_box(Some("only-from-anchor"), "src", 20.0, 20.0, "#dc2626"),
                                    anchor_box(None, "dst", 240.0, 20.0, "#2563eb"),
                                    anchor_box(None, "mid", 130.0, 110.0, "#16a34a")
                                ]
                            },
                            "connectors": [{
                                "type": "edge",
                                "from": { "anchor": "src", "side": "right" },
                                "to": { "anchor": "dst", "side": "left" },
                                "route": { "type": "straight" },
                                "stroke": { "weight": 3.0, "color": "#dc2626" },
                                "endArrow": "triangle"
                            }]
                        }
                    }
                }
            ]
        }
    });

    let page_b = json!({
        "type": "page",
        "id": "po-b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "id": "hdr",
                        "width": 616.0,
                        "height": 24.0,
                        "fill": { "type": "solid", "color": "#1e3a8a" },
                        "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Act II Header" }]
                        }
                    }
                },
                {
                    "inset": { "top": 44.0, "right": 0.0, "bottom": 0.0, "left": 460.0 },
                    "node": {
                        "type": "box",
                        "id": "topology-bar",
                        "width": 168.0,
                        "height": 64.0,
                        "radius": 4.0,
                        "fill": { "type": "solid", "color": "#2563eb" }
                    }
                },
                {
                    "inset": { "top": 44.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
                    "node": {
                        "type": "box",
                        "width": 220.0,
                        "height": 130.0,
                        "child": {
                            "type": "chart",
                            "id": "rev-2030",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [80.0, 92.0],
                                "actualColor": "#2563eb",
                                "yLim": [0.0, 100.0],
                                "showValues": false
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 184.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 616.0,
                        "height": 164.0,
                        "child": {
                            "type": "diagram",
                            "id": "arch-b",
                            "child": {
                                "type": "layer",
                                "children": [
                                    anchor_box(None, "src", 20.0, 70.0, "#dc2626"),
                                    anchor_box(None, "dst", 300.0, 70.0, "#2563eb"),
                                    anchor_box(None, "mid", 200.0, 110.0, "#16a34a")
                                ]
                            },
                            "connectors": [{
                                "type": "edge",
                                "from": { "anchor": "src", "side": "right" },
                                "to": { "anchor": "dst", "side": "left" },
                                "route": { "type": "elbow", "bend": { "type": "offset", "value": 24.0 } },
                                "stroke": { "weight": 3.0, "color": "#2563eb" },
                                "endArrow": "triangle"
                            }]
                        }
                    }
                }
            ]
        }
    });

    let page_same = json!({
        "type": "page",
        "id": "po-same",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 616.0,
                        "height": 20.0,
                        "fill": { "type": "solid", "color": "#16a34a" }
                    }
                },
                {
                    "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
                    "node": {
                        "type": "box",
                        "id": "box-left",
                        "width": 100.0,
                        "height": 80.0,
                        "radius": 6.0,
                        "fill": { "type": "solid", "color": "#dc2626" }
                    }
                },
                {
                    "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 420.0 },
                    "node": {
                        "type": "box",
                        "id": "box-right",
                        "width": 140.0,
                        "height": 100.0,
                        "radius": 12.0,
                        "fill": { "type": "solid", "color": "#2563eb" }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [page_a, page_b, page_same]
    });
    let spec_json = serde_json::to_string(&spec)?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;
    if compiled.has_errors() {
        return Err(format!(
            "morph_pair_overrides fixture produced hard diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }
    fs::write(dir.join("spec.json"), &spec_json)?;

    let mut session = compiled.raster_session(&RasterOptions {
        size: RasterSize::Canvas {
            width: 640,
            height: 360,
        },
    })?;

    // Case 1: cross-page exclude (`hdr` + one-sided `only-from-anchor`) + pairs (box, chart, diagram).
    let cross_spec = TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: vec!["hdr".to_owned(), "only-from-anchor".to_owned()],
            pairs: vec![
                MorphPair {
                    from: "hero-card".to_owned(),
                    to: "topology-bar".to_owned(),
                },
                MorphPair {
                    from: "rev-2024".to_owned(),
                    to: "rev-2030".to_owned(),
                },
                MorphPair {
                    from: "arch-a".to_owned(),
                    to: "arch-b".to_owned(),
                },
            ],
        },
        progress: 0.5,
        from_state: None,
        to_state: None,
    };
    let cross_json = serde_json::to_string(&cross_spec)?;
    let pa = PageSelector::Id("po-a".to_owned());
    let pb = PageSelector::Id("po-b".to_owned());
    let cross_frame = session.render_transition(&pa, &pb, &cross_spec)?;
    let cross_png = session.render_transition_png(&pa, &pb, &cross_spec)?;
    fs::write(dir.join("morph_cross_overrides.json"), &cross_json)?;
    fs::write(dir.join("morph_cross_overrides.rgba"), cross_frame.pixels())?;
    fs::write(dir.join("morph_cross_overrides.png"), &cross_png)?;

    // Case 2: same-page asymmetric pair (`box-left -> box-right`) with blink-free static chrome.
    let same_spec = TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: vec![MorphPair {
                from: "box-left".to_owned(),
                to: "box-right".to_owned(),
            }],
        },
        progress: 0.5,
        from_state: None,
        to_state: None,
    };
    let same_json = serde_json::to_string(&same_spec)?;
    let ps = PageSelector::Id("po-same".to_owned());
    let same_frame = session.render_transition(&ps, &ps, &same_spec)?;
    let same_png = session.render_transition_png(&ps, &ps, &same_spec)?;
    fs::write(dir.join("morph_same_page_asymmetric.json"), &same_json)?;
    fs::write(
        dir.join("morph_same_page_asymmetric.rgba"),
        same_frame.pixels(),
    )?;
    fs::write(dir.join("morph_same_page_asymmetric.png"), &same_png)?;

    Ok(())
}

#[cfg(feature = "raster")]
fn write_morph_chart_ticking_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let mut themes = standard_themes();
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#16a34a", "#f59e0b", "#dc2626"],
        "actualColor": "#2563eb",
        "forecastColor": "#93c5fd",
        "positiveColor": "#16a34a",
        "negativeColor": "#dc2626",
        "mutedBarColor": "#94a3b8",
        "axisColor": "#111827",
        "gridColor": "#e2e8f0",
        "labelColor": "#111827",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#dc2626",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 155.0 },
        "minPlotSize": { "width": 50.0, "height": 30.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        light.insert("chart".to_owned(), chart_theme);
    }

    let tick_a = json!({
        "type": "page",
        "id": "tick-a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tick-bars",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["A", "B", "C"],
                                "values": [10.0, 100.0, 120.0],
                                "actualColor": "#2563eb",
                                "highlights": [{ "indices": [0], "color": "#dc2626" }],
                                "yLim": [0.0, 240.0],
                                "showValues": true,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tick-bridge",
                            "spec": {
                                "type": "varianceBridge",
                                "valueFmt": "${:,.0f}M",
                                "steps": [
                                    { "label": "Start", "kind": "total", "value": 100.0 },
                                    { "label": "Swing", "kind": "delta", "value": -40.0 },
                                    { "label": "End", "kind": "total", "value": 60.0 }
                                ]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tick-treemap",
                            "spec": {
                                "type": "treemap",
                                "valueFmt": "${:,.0f}M",
                                "tileLabels": "nameValueAndPercent",
                                "items": [
                                    { "label": "Alpha", "value": 100.0, "color": "#2563eb" },
                                    { "label": "Beta", "value": 300.0, "color": "#16a34a" }
                                ]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tick-sankey",
                            "spec": {
                                "type": "sankey",
                                "valueFmt": "{:,.0f}",
                                "nodeLabels": "nameAndValue",
                                "stages": [
                                    { "nodes": [{ "id": "src", "label": "In", "color": "#2563eb" }] },
                                    { "nodes": [{ "id": "mid", "label": "Core", "color": "#16a34a" }] },
                                    { "nodes": [{ "id": "dst", "label": "Out", "color": "#f59e0b" }] }
                                ],
                                "links": [
                                    { "source": "src", "target": "mid", "value": 98.0 },
                                    { "source": "mid", "target": "dst", "value": 98.0 }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let tick_b = json!({
        "type": "page",
        "id": "tick-b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tick-bars",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["A", "B", "C"],
                                "values": [25.0, 200.0, 120.0],
                                "actualColor": "#2563eb",
                                "highlights": [{ "indices": [1], "color": "#dc2626" }],
                                "yLim": [0.0, 240.0],
                                "showValues": true,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 353.0 },
                    "node": {
                        "type": "box",
                        "width": 250.0,
                        "height": 145.0,
                        "child": {
                            "type": "chart",
                            "id": "tick-bridge",
                            "spec": {
                                "type": "varianceBridge",
                                "valueFmt": "${:,.0f}M",
                                "steps": [
                                    { "label": "Start", "kind": "total", "value": 120.0 },
                                    { "label": "Swing", "kind": "delta", "value": 60.0 },
                                    { "label": "End", "kind": "total", "value": 180.0 }
                                ]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tick-treemap",
                            "spec": {
                                "type": "treemap",
                                "valueFmt": "${:,.0f}M",
                                "tileLabels": "nameValueAndPercent",
                                "items": [
                                    { "label": "Alpha", "value": 200.0, "color": "#2563eb" },
                                    { "label": "Beta", "value": 200.0, "color": "#16a34a" }
                                ]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tick-sankey",
                            "spec": {
                                "type": "sankey",
                                "valueFmt": "{:,.0f}",
                                "nodeLabels": "nameAndValue",
                                "stages": [
                                    { "nodes": [{ "id": "src", "label": "In", "color": "#2563eb" }] },
                                    { "nodes": [{ "id": "mid", "label": "Core", "color": "#16a34a" }] },
                                    { "nodes": [{ "id": "dst", "label": "Out", "color": "#f59e0b" }] }
                                ],
                                "links": [
                                    { "source": "src", "target": "mid", "value": 1240.0 },
                                    { "source": "mid", "target": "dst", "value": 1240.0 }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [tick_a, tick_b]
    });
    let spec_json = serde_json::to_string(&spec)?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;
    if compiled.has_errors() {
        return Err(format!(
            "morph_chart_ticking fixture produced hard diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }
    fs::write(dir.join("spec.json"), &spec_json)?;

    let mut session = compiled.raster_session(&RasterOptions {
        size: RasterSize::Canvas {
            width: 640,
            height: 360,
        },
    })?;
    let pa = PageSelector::Id("tick-a".to_owned());
    let pb = PageSelector::Id("tick-b".to_owned());

    for (name, progress) in [("morph_tick_mid", 0.4_f32), ("morph_tick_wide", 0.8_f32)] {
        let trans_spec = TransitionSpec {
            kind: TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: Vec::new(),
            },
            progress,
            from_state: None,
            to_state: None,
        };
        let trans_json = serde_json::to_string(&trans_spec)?;
        let frame = session.render_transition(&pa, &pb, &trans_spec)?;
        let png = session.render_transition_png(&pa, &pb, &trans_spec)?;
        fs::write(dir.join(format!("{name}.json")), &trans_json)?;
        fs::write(dir.join(format!("{name}.rgba")), frame.pixels())?;
        fs::write(dir.join(format!("{name}.png")), &png)?;
    }

    Ok(())
}

#[cfg(feature = "raster")]
fn write_morph_chart_split_rect_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let mut themes = standard_themes();
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#16a34a", "#f59e0b", "#dc2626"],
        "actualColor": "#2563eb",
        "forecastColor": "#93c5fd",
        "positiveColor": "#16a34a",
        "negativeColor": "#dc2626",
        "mutedBarColor": "#94a3b8",
        "axisColor": "#111827",
        "gridColor": "#d1d5db",
        "labelColor": "#111827",
        "mutedLabelColor": "#6b7280",
        "forecastZoneFill": "#f3f4f6",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#111827",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#dc2626",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 155.0 },
        "minPlotSize": { "width": 50.0, "height": 30.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        light.insert("chart".to_owned(), chart_theme);
    }

    let split_a = json!({
        "type": "page",
        "id": "split-a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "stacked-split",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2", "Q3"],
                                "values": [100.0, 120.0, 90.0],
                                "valueFmt": "${:,.0f}M",
                                "yLim": [0.0, 180.0],
                                "showValues": true,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "grouped-div",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["A", "B"],
                                "values": [60.0, 50.0],
                                "yLim": [-60.0, 100.0],
                                "showValues": true,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tm-squarified",
                            "spec": {
                                "type": "treemap",
                                "tileLabels": "name",
                                "items": [
                                    { "label": "US", "value": 120.0, "color": "#2563eb" },
                                    { "label": "EU", "value": 80.0, "color": "#16a34a" }
                                ]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tm-columns",
                            "spec": {
                                "type": "treemap",
                                "tileLabels": "name",
                                "items": [
                                    { "label": "North", "value": 110.0, "color": "#2563eb" },
                                    { "label": "South", "value": 90.0, "color": "#f59e0b" }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let split_b = json!({
        "type": "page",
        "id": "split-b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "stacked-split",
                            "spec": {
                                "type": "stackedTimelineBars",
                                "categories": ["Q1", "Q2", "Q3"],
                                "series": [
                                    { "name": "Core", "values": [70.0, 60.0, 50.0], "color": "#2563eb" },
                                    { "name": "Cloud", "values": [40.0, 35.0, 35.0], "color": "#16a34a" },
                                    { "name": "Edge", "values": [30.0, 25.0, 25.0], "color": "#f59e0b" }
                                ],
                                "valueFmt": "${:,.0f}M",
                                "yLim": [0.0, 180.0],
                                "showTotals": true,
                                "segmentLabels": "fit",
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "grouped-div",
                            "spec": {
                                "type": "groupedBars",
                                "categories": ["A", "B"],
                                "series": [
                                    { "name": "Upside", "values": [60.0, 55.0], "color": "#2563eb" },
                                    { "name": "Drag", "values": [-40.0, 25.0], "color": "#dc2626" }
                                ],
                                "yLim": [-60.0, 100.0],
                                "showValues": true,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tm-squarified",
                            "spec": {
                                "type": "groupedTreemap",
                                "tiling": "squarified",
                                "groupLabels": "name",
                                "tileLabels": "name",
                                "groups": [
                                    {
                                        "label": "US",
                                        "color": "#2563eb",
                                        "items": [
                                            { "label": "SaaS", "value": 60.0 },
                                            { "label": "Infra", "value": 35.0 },
                                            { "label": "Ops", "value": 25.0 }
                                        ]
                                    },
                                    {
                                        "label": "EU",
                                        "color": "#16a34a",
                                        "items": [
                                            { "label": "Core", "value": 50.0 },
                                            { "label": "Pro", "value": 30.0 }
                                        ]
                                    }
                                ]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "tm-columns",
                            "spec": {
                                "type": "groupedTreemap",
                                "tiling": "columns",
                                "groupLabels": "name",
                                "showGroupTotals": true,
                                "tileLabels": "name",
                                "groups": [
                                    {
                                        "label": "North",
                                        "color": "#2563eb",
                                        "items": [
                                            { "label": "A", "value": 65.0 },
                                            { "label": "B", "value": 45.0 }
                                        ]
                                    },
                                    {
                                        "label": "South",
                                        "color": "#f59e0b",
                                        "items": [
                                            { "label": "C", "value": 55.0 },
                                            { "label": "D", "value": 35.0 }
                                        ]
                                    }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let axis2_a = json!({
        "type": "page",
        "id": "axis2-a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 312.0,
                        "child": {
                            "type": "chart",
                            "id": "axis2-bars",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Enterprise", "SMB"],
                                "values": [180.0, 120.0],
                                "showValues": true,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 312.0,
                        "child": {
                            "type": "chart",
                            "id": "axis2-tm",
                            "spec": {
                                "type": "treemap",
                                "tileLabels": "name",
                                "items": [
                                    { "label": "Enterprise", "value": 180.0, "color": "#2563eb" },
                                    { "label": "SMB", "value": 120.0, "color": "#16a34a" }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let axis2_b = json!({
        "type": "page",
        "id": "axis2-b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 312.0,
                        "child": {
                            "type": "chart",
                            "id": "axis2-bars",
                            "spec": {
                                "type": "stackedTimelineBars",
                                "categories": ["Q1", "Q2", "Q3", "Q4"],
                                "series": [
                                    { "name": "Enterprise", "values": [40.0, 45.0, 45.0, 50.0], "color": "#2563eb" },
                                    { "name": "SMB", "values": [25.0, 30.0, 30.0, 35.0], "color": "#16a34a" }
                                ],
                                "showTotals": false,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 312.0,
                        "child": {
                            "type": "chart",
                            "id": "axis2-tm",
                            "spec": {
                                "type": "groupedBars",
                                "categories": ["Q1", "Q2", "Q3"],
                                "series": [
                                    { "name": "Enterprise", "values": [55.0, 60.0, 65.0], "color": "#2563eb" },
                                    { "name": "SMB", "values": [35.0, 40.0, 45.0], "color": "#16a34a" }
                                ],
                                "showValues": false,
                                "legendLoc": "none"
                            }
                        }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [split_a, split_b, axis2_a, axis2_b]
    });
    let spec_json = serde_json::to_string(&spec)?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;
    if compiled.has_errors() {
        return Err(format!(
            "morph_chart_split_rect fixture produced hard diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }
    fs::write(dir.join("spec.json"), &spec_json)?;

    let mut session = compiled.raster_session(&RasterOptions {
        size: RasterSize::Canvas {
            width: 640,
            height: 360,
        },
    })?;

    let dim_stacked = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::ChartRole {
                id: "stacked-split".to_owned(),
                role: ChartRole::Data,
            },
            opacity: Some(0.25),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };

    let cases: [(&str, &str, &str, TransitionSpec); 5] = [
        (
            "split_axis1_mid",
            "split-a",
            "split-b",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        ),
        (
            "split_axis1_dimmed",
            "split-a",
            "split-b",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.25,
                from_state: Some(dim_stacked.clone()),
                to_state: Some(dim_stacked),
            },
        ),
        (
            "merge_axis1_rev",
            "split-b",
            "split-a",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        ),
        (
            "split_axis2_mid",
            "axis2-a",
            "axis2-b",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        ),
        (
            "merge_axis2_rev",
            "axis2-b",
            "axis2-a",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        ),
    ];

    for (name, from_id, to_id, trans_spec) in cases {
        let pa = PageSelector::Id(from_id.to_owned());
        let pb = PageSelector::Id(to_id.to_owned());
        let trans_json = serde_json::to_string(&trans_spec)?;
        let frame = session.render_transition(&pa, &pb, &trans_spec)?;
        let png = session.render_transition_png(&pa, &pb, &trans_spec)?;
        fs::write(dir.join(format!("{name}.json")), &trans_json)?;
        fs::write(dir.join(format!("{name}.rgba")), frame.pixels())?;
        fs::write(dir.join(format!("{name}.png")), &png)?;
    }

    Ok(())
}

#[cfg(feature = "raster")]
fn write_morph_chart_split_contour_fixture(
    dir: &Path,
    fonts: &FontSet,
) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let mut themes = standard_themes();
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#16a34a", "#f59e0b", "#dc2626"],
        "actualColor": "#2563eb",
        "forecastColor": "#93c5fd",
        "positiveColor": "#16a34a",
        "negativeColor": "#dc2626",
        "mutedBarColor": "#94a3b8",
        "axisColor": "#111827",
        "gridColor": "#d1d5db",
        "labelColor": "#111827",
        "mutedLabelColor": "#6b7280",
        "forecastZoneFill": "#f3f4f6",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#111827",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#dc2626",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 155.0 },
        "minPlotSize": { "width": 50.0, "height": 30.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        light.insert("chart".to_owned(), chart_theme);
    }

    let polar_a = json!({
        "type": "page",
        "id": "polar-a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "pie-stacked",
                            "spec": {
                                "type": "pie",
                                "slices": [
                                    { "label": "Alpha", "value": 72.0, "color": "#2563eb" },
                                    { "label": "Beta", "value": 24.0, "color": "#16a34a" },
                                    { "label": "Gamma", "value": 4.0, "color": "#f59e0b" }
                                ],
                                "valueFmt": "${:,.0f}M",
                                "sliceLabels": "value",
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "donut-grouped",
                            "spec": {
                                "type": "donut",
                                "innerRadiusRatio": 0.55,
                                "slices": [
                                    { "label": "Enterprise", "value": 50.0, "color": "#2563eb" },
                                    { "label": "SMB", "value": 50.0, "color": "#16a34a" }
                                ],
                                "sliceLabels": "none",
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "hollow-treemap",
                            "spec": {
                                "type": "donut",
                                "innerRadiusRatio": 0.58,
                                "centerValue": "100%",
                                "centerLabel": "Total",
                                "slices": [
                                    { "label": "Total", "value": 100.0, "color": "#2563eb" }
                                ],
                                "sliceLabels": "none",
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "lollipop-treemap",
                            "spec": {
                                "type": "timelineBars",
                                "style": "lollipop",
                                "categories": ["US", "EU"],
                                "values": [120.0, 80.0],
                                "showValues": false,
                                "legendLoc": "none"
                            }
                        }
                    }
                }
            ]
        }
    });

    let polar_b = json!({
        "type": "page",
        "id": "polar-b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "pie-stacked",
                            "spec": {
                                "type": "stackedTimelineBars",
                                "categories": ["Alpha", "Beta", "Gamma"],
                                "series": [
                                    { "name": "Core", "values": [50.0, 20.0, 10.0], "color": "#2563eb" },
                                    { "name": "Cloud", "values": [35.0, 15.0, 8.0], "color": "#16a34a" },
                                    { "name": "Edge", "values": [25.0, 10.0, 6.0], "color": "#f59e0b" }
                                ],
                                "valueFmt": "${:,.0f}M",
                                "showTotals": true,
                                "segmentLabels": "none",
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "donut-grouped",
                            "spec": {
                                "type": "groupedBars",
                                "categories": ["Q1", "Q2", "Q3"],
                                "series": [
                                    { "name": "Enterprise", "values": [45.0, 55.0, 65.0], "color": "#2563eb" },
                                    { "name": "SMB", "values": [30.0, 35.0, 40.0], "color": "#16a34a" }
                                ],
                                "showValues": false,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "hollow-treemap",
                            "spec": {
                                "type": "groupedTreemap",
                                "tiling": "squarified",
                                "groupLabels": "name",
                                "tileLabels": "name",
                                "groups": [
                                    {
                                        "label": "Total",
                                        "color": "#2563eb",
                                        "items": [
                                            { "label": "Core", "value": 45.0, "color": "#2563eb" },
                                            { "label": "Cloud", "value": 35.0, "color": "#16a34a" },
                                            { "label": "Edge", "value": 20.0, "color": "#f59e0b" }
                                        ]
                                    }
                                ]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 186.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 162.0,
                        "child": {
                            "type": "chart",
                            "id": "lollipop-treemap",
                            "spec": {
                                "type": "groupedTreemap",
                                "tiling": "squarified",
                                "groupLabels": "name",
                                "tileLabels": "name",
                                "groups": [
                                    {
                                        "label": "US",
                                        "color": "#2563eb",
                                        "items": [
                                            { "label": "SaaS", "value": 70.0, "color": "#2563eb" },
                                            { "label": "Ops", "value": 50.0, "color": "#16a34a" }
                                        ]
                                    },
                                    {
                                        "label": "EU",
                                        "color": "#f59e0b",
                                        "items": [
                                            { "label": "Core", "value": 50.0, "color": "#f59e0b" },
                                            { "label": "Pro", "value": 30.0, "color": "#dc2626" }
                                        ]
                                    }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let bubble_a = json!({
        "type": "page",
        "id": "bubble-a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 312.0,
                        "child": {
                            "type": "chart",
                            "id": "bar-bubble",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Cluster", "Peer"],
                                "values": [120.0, 80.0],
                                "showValues": false,
                                "legendLoc": "none"
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 312.0,
                        "child": {
                            "type": "chart",
                            "id": "pie-bubble",
                            "spec": {
                                "type": "pie",
                                "slices": [
                                    { "label": "Cluster", "value": 65.0, "color": "#2563eb" },
                                    { "label": "Peer", "value": 35.0, "color": "#16a34a" }
                                ],
                                "sliceLabels": "none",
                                "legendLoc": "none"
                            }
                        }
                    }
                }
            ]
        }
    });

    let bubble_b = json!({
        "type": "page",
        "id": "bubble-b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 12.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 312.0,
                        "child": {
                            "type": "chart",
                            "id": "bar-bubble",
                            "spec": {
                                "type": "bubble",
                                "xLim": [0.0, 10.0],
                                "yLim": [0.0, 10.0],
                                "sizeMax": 100.0,
                                "sizeLegendLoc": "none",
                                "gridlines": "none",
                                "legendLoc": "none",
                                "series": [
                                    {
                                        "name": "Cluster",
                                        "color": "#2563eb",
                                        "points": [
                                            { "x": 3.5, "y": 5.0, "size": 100.0 },
                                            { "x": 4.2, "y": 5.3, "size": 45.0 },
                                            { "x": 3.8, "y": 4.5, "size": 30.0 }
                                        ]
                                    },
                                    {
                                        "name": "Peer",
                                        "color": "#dc2626",
                                        "points": [
                                            { "x": 7.2, "y": 6.0, "size": 80.0 },
                                            { "x": 7.8, "y": 5.7, "size": 35.0 }
                                        ]
                                    }
                                ]
                            }
                        }
                    }
                },
                {
                    "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 328.0 },
                    "node": {
                        "type": "box",
                        "width": 300.0,
                        "height": 312.0,
                        "child": {
                            "type": "chart",
                            "id": "pie-bubble",
                            "spec": {
                                "type": "bubble",
                                "xLim": [0.0, 10.0],
                                "yLim": [0.0, 10.0],
                                "sizeMax": 100.0,
                                "sizeLegendLoc": "none",
                                "gridlines": "none",
                                "legendLoc": "none",
                                "series": [
                                    {
                                        "name": "Cluster",
                                        "color": "#2563eb",
                                        "points": [
                                            { "x": 3.5, "y": 5.0, "size": 95.0 },
                                            { "x": 4.1, "y": 5.2, "size": 40.0 }
                                        ]
                                    },
                                    {
                                        "name": "Peer",
                                        "color": "#16a34a",
                                        "points": [
                                            { "x": 7.2, "y": 5.8, "size": 70.0 },
                                            { "x": 7.7, "y": 5.5, "size": 30.0 }
                                        ]
                                    }
                                ]
                            }
                        }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [polar_a, polar_b, bubble_a, bubble_b]
    });
    let spec_json = serde_json::to_string(&spec)?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;
    if compiled.has_errors() {
        return Err(format!(
            "morph_chart_split_contour fixture produced hard diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }
    fs::write(dir.join("spec.json"), &spec_json)?;

    let mut session = compiled.raster_session(&RasterOptions {
        size: RasterSize::Canvas {
            width: 640,
            height: 360,
        },
    })?;

    let dim_bubbles = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "bar-bubble".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: Some(0.25),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "pie-bubble".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: Some(0.25),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
        ],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };

    let cases: [(&str, &str, &str, TransitionSpec); 6] = [
        (
            "split_polar_early",
            "polar-a",
            "polar-b",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.01,
                from_state: None,
                to_state: None,
            },
        ),
        (
            "split_polar_mid",
            "polar-a",
            "polar-b",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        ),
        (
            "merge_polar_rev",
            "polar-b",
            "polar-a",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        ),
        (
            "split_bubble_mid",
            "bubble-a",
            "bubble-b",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        ),
        (
            "split_bubble_dimmed",
            "bubble-a",
            "bubble-b",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.75,
                from_state: Some(dim_bubbles.clone()),
                to_state: Some(dim_bubbles.clone()),
            },
        ),
        (
            "merge_bubble_rev",
            "bubble-b",
            "bubble-a",
            TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.25,
                from_state: Some(dim_bubbles.clone()),
                to_state: Some(dim_bubbles),
            },
        ),
    ];

    for (name, from_id, to_id, trans_spec) in cases {
        let pa = PageSelector::Id(from_id.to_owned());
        let pb = PageSelector::Id(to_id.to_owned());
        let trans_json = serde_json::to_string(&trans_spec)?;
        let frame = session.render_transition(&pa, &pb, &trans_spec)?;
        let png = session.render_transition_png(&pa, &pb, &trans_spec)?;
        fs::write(dir.join(format!("{name}.json")), &trans_json)?;
        fs::write(dir.join(format!("{name}.rgba")), frame.pixels())?;
        fs::write(dir.join(format!("{name}.png")), &png)?;
    }

    Ok(())
}

fn write_failing_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let spec_json = serde_json::to_string(&build_failing_spec())?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;

    let codes: BTreeSet<DiagnosticCode> = compiled.diagnostics().iter().map(|d| d.code).collect();
    for expected in [
        DiagnosticCode::Overflow,
        DiagnosticCode::MissingGlyph,
        DiagnosticCode::UnboundedSize,
        DiagnosticCode::GridCollision,
        DiagnosticCode::GridOutOfBounds,
    ] {
        if !codes.contains(&expected) {
            return Err(format!("failing fixture missing expected {expected:?}: {codes:?}").into());
        }
    }

    match compiled.emit_pdf() {
        Err(err) if err.code() == ErrorCode::EmitBlocked => {}
        other => {
            return Err(format!(
                "expected EmitBlocked on failing fixture, got {:?}",
                other.map(|bytes| bytes.len())
            )
            .into());
        }
    }

    #[cfg(feature = "pptx")]
    match compiled.emit_pptx(&PptxOptions::default()) {
        Err(err) if err.code() == ErrorCode::EmitBlocked => {}
        other => {
            return Err(format!(
                "expected EmitBlocked on failing fixture PPTX, got {:?}",
                other.map(|bytes| bytes.len())
            )
            .into());
        }
    }

    #[cfg(feature = "raster")]
    match compiled.raster_session(&RasterOptions::default()) {
        Err(err) if err.code() == ErrorCode::EmitBlocked => {}
        other => {
            return Err(format!(
                "expected EmitBlocked on failing fixture raster_session, got {other:?}"
            )
            .into());
        }
    }

    let summary = compiled.summary();
    if summary.can_emit_pdf {
        return Err("failing fixture unexpectedly reported can_emit_pdf == true".into());
    }

    fs::write(dir.join("spec.json"), &spec_json)?;
    fs::write(
        dir.join("diagnostics.json"),
        serde_json::to_string(compiled.diagnostics())?,
    )?;
    fs::write(dir.join("summary.json"), serde_json::to_string(&summary)?)?;
    fs::write(
        dir.join("layout_collapsed.md"),
        compiled.to_markdown(MarkdownView::Layout, &MarkdownOptions::default())?,
    )?;
    fs::write(
        dir.join("debug_default.pdf"),
        compiled.emit_debug_pdf(&DebugPdfOptions::default())?,
    )?;
    Ok(())
}

fn write_hero_overwrite_fixture(
    fixtures_dir: &Path,
    fonts: &FontSet,
    jpeg_bytes: &[u8],
) -> Result<(), Box<dyn Error>> {
    let spec_json = serde_json::to_string(&build_single_image_spec("hero"))?;
    let mut images = ImageAssets::new();
    images.insert("hero", jpeg_bytes.to_vec());
    let compiled = compile(&spec_json, fonts, &images)?;
    let pdf = compiled.emit_pdf()?;

    fs::write(fixtures_dir.join("hero_spec.json"), &spec_json)?;
    fs::write(fixtures_dir.join("hero_jpeg.pdf"), &pdf)?;
    Ok(())
}

fn standard_themes() -> Value {
    let financial = json!({
        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "headerPadding": { "top": 5.0, "right": 6.0, "bottom": 5.0, "left": 6.0 },
        "valign": "center",
        "textStyle": "mono",
        "headerTextStyle": "small",
        "sectionTextStyle": "small",
        "subtotalTextStyle": "mono",
        "totalTextStyle": "mono",
        "baseFill": { "type": "solid", "color": "bg" },
        "headerFill": { "type": "solid", "color": "accent" },
        "stripeFill": { "type": "solid", "color": "surface" },
        "sectionFill": { "type": "solid", "color": "surface" },
        "subtotalFill": { "type": "solid", "color": "bg" },
        "totalFill": { "type": "solid", "color": "surface" },
        "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
        "headerBottom": { "type": "solid", "weight": 0.75, "color": "ink" },
        "rowRule": { "type": "dotted", "weight": 0.5, "color": "border" },
        "totalTop": { "type": "solid", "weight": 0.75, "color": "ink" },
        "bottomRule": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" },
        "colRule": { "type": "solid", "weight": 0.5, "color": "border" }
    });

    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "ink": "#111827",
                "muted": "#4b5563",
                "accent": "#2563eb",
                "border": "#d1d5db",
                "onAccent": "#ffffff"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "mono": ["JetBrains Mono"]
            },
            "textStyles": {
                "heading": {
                    "fontRole": "sans",
                    "size": 18.0,
                    "weight": 700,
                    "leading": 22.0,
                    "color": "ink"
                },
                "body": {
                    "fontRole": "sans",
                    "size": 10.0,
                    "weight": 400,
                    "leading": 14.0,
                    "color": "ink",
                    "linkColor": "accent",
                    "linkUnderline": true
                },
                "small": {
                    "fontRole": "sans",
                    "size": 8.5,
                    "weight": 600,
                    "leading": 11.0,
                    "color": "ink"
                },
                "mono": {
                    "fontRole": "mono",
                    "size": 8.5,
                    "weight": 400,
                    "leading": 11.0,
                    "color": "ink",
                    "tnum": true
                }
            },
            "tableStyles": {
                "financial": financial.clone()
            }
        },
        "dark": {
            "colors": {
                "bg": "#0f172a",
                "surface": "#1e293b",
                "ink": "#f8fafc",
                "muted": "#cbd5e1",
                "accent": "#38bdf8",
                "border": "#334155",
                "onAccent": "#0f172a"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "mono": ["JetBrains Mono"]
            },
            "textStyles": {
                "heading": {
                    "fontRole": "sans",
                    "size": 18.0,
                    "weight": 700,
                    "leading": 22.0,
                    "color": "ink"
                },
                "body": {
                    "fontRole": "sans",
                    "size": 10.0,
                    "weight": 400,
                    "leading": 14.0,
                    "color": "ink",
                    "linkColor": "accent",
                    "linkUnderline": true
                },
                "small": {
                    "fontRole": "sans",
                    "size": 8.5,
                    "weight": 600,
                    "leading": 11.0,
                    "color": "ink"
                },
                "mono": {
                    "fontRole": "mono",
                    "size": 8.5,
                    "weight": 400,
                    "leading": 11.0,
                    "color": "ink",
                    "tnum": true
                }
            },
            "tableStyles": {
                "financial": financial
            }
        }
    })
}

fn build_summary_table() -> Value {
    json!({
        "type": "table",
        "tableStyle": "financial",
        "label": "summary-table",
        "columns": [
            { "width": { "type": "auto" } },
            { "width": { "type": "pt", "value": 72.0 }, "align": "end" },
            { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
        ],
        "headers": [
            {
                "cells": [
                    { "color": "onAccent", "runs": [{ "type": "text", "text": "Metric" }] },
                    { "colSpan": 2, "align": "center", "color": "onAccent", "runs": [{ "type": "text", "text": "FY24–FY25" }] }
                ]
            }
        ],
        "rows": [
            {
                "kind": "section",
                "cells": [
                    { "colSpan": 3, "runs": [{ "type": "text", "text": "Core Revenue" }] }
                ]
            },
            {
                "cells": [
                    { "indent": 6.0, "runs": [{ "type": "text", "text": "Subscriptions" }] },
                    { "runs": [{ "type": "text", "text": "1,240" }] },
                    { "runs": [{ "type": "text", "text": "1,510" }] }
                ]
            },
            {
                "cells": [
                    { "indent": 6.0, "runs": [{ "type": "text", "text": "Services" }] },
                    { "runs": [{ "type": "text", "text": "310" }] },
                    { "runs": [{ "type": "text", "text": "390" }] }
                ]
            },
            {
                "kind": "subtotal",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Subtotal" }] },
                    { "runs": [{ "type": "text", "text": "1,550" }] },
                    { "runs": [{ "type": "text", "text": "1,900" }] }
                ]
            },
            {
                "kind": "total",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Total" }] },
                    { "runs": [{ "type": "text", "text": "1,550" }] },
                    { "runs": [{ "type": "text", "text": "1,900" }] }
                ]
            }
        ]
    })
}

fn build_dark_band() -> Value {
    let highlights_list = json!({
        "type": "list",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 4.0 },
        "markerColor": "accent",
        "indent": 12.0,
        "subIndent": 12.0,
        "itemGap": 4.0,
        "label": "highlights",
        "items": [
            {
                "runs": [{ "type": "text", "text": "Deterministic shaping" }],
                "children": [
                    { "runs": [{ "type": "text", "text": "Nested bullet item" }] }
                ]
            },
            {
                "runs": [{ "type": "text", "text": "Zero filesystem I/O" }]
            }
        ]
    });

    json!({
        "type": "box",
        "theme": "dark",
        "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
        "fill": { "type": "solid", "color": "bg" },
        "stroke": {
            "top": { "weight": 2.0, "color": "accent", "style": "solid" },
            "left": { "weight": 3.0, "color": "accent", "style": "solid" }
        },
        "label": "dark-band",
        "child": {
            "type": "row",
            "gap": 16.0,
            "valign": "start",
            "children": [
                {
                    "size": { "type": "flex", "weight": 1.0 },
                    "node": highlights_list
                },
                {
                    "size": { "type": "flex", "weight": 2.0 },
                    "node": build_summary_table()
                }
            ]
        }
    })
}

fn build_cover_page() -> Value {
    let rich_body = json!({
        "type": "text",
        "textStyle": "body",
        "runs": [
            { "type": "text", "text": "Verified with " },
            { "type": "strong", "runs": [{ "type": "text", "text": "bold" }] },
            { "type": "text", "text": ", " },
            { "type": "emph", "runs": [{ "type": "text", "text": "italic" }] },
            { "type": "text", "text": ", note" },
            { "type": "sup", "runs": [{ "type": "text", "text": "1" }] },
            { "type": "text", "text": ", " },
            {
                "type": "link",
                "href": "https://example.com/report",
                "runs": [{ "type": "text", "text": "external docs" }]
            },
            { "type": "text", "text": ", and " },
            {
                "type": "link",
                "href": "#exhibit",
                "runs": [
                    { "type": "text", "text": "page " },
                    { "type": "pageRef", "targetId": "exhibit" }
                ]
            },
            { "type": "text", "text": " (current " },
            { "type": "pageNumber" },
            { "type": "text", "text": " of " },
            { "type": "totalPages" },
            { "type": "text", "text": ")." }
        ]
    });

    let hero_card = json!({
        "type": "box",
        "padding": { "top": 18.0, "right": 18.0, "bottom": 18.0, "left": 18.0 },
        "fill": {
            "type": "linearGradient",
            "start": { "x": 0.0, "y": 0.0 },
            "end": { "x": 0.0, "y": 1.0 },
            "stops": [
                { "offset": 0.0, "color": "bg" },
                { "offset": 1.0, "color": "surface" }
            ]
        },
        "radius": 10.0,
        "clip": true,
        "opacity": 0.96,
        "label": "hero-card",
        "child": {
            "type": "stack",
            "gap": 12.0,
            "align": "stretch",
            "children": [
                {
                    "node": {
                        "type": "text",
                        "textStyle": "heading",
                        "label": "title",
                        "runs": [
                            { "type": "text", "text": "Executive Parity Briefing" }
                        ]
                    }
                },
                { "node": rich_body },
                {
                    "node": {
                        "type": "rule",
                        "direction": "horizontal",
                        "weight": 1.0,
                        "color": "border",
                        "style": "dashed"
                    }
                },
                { "node": build_dark_band() }
            ]
        }
    });

    let corner_badge = json!({
        "type": "box",
        "padding": { "top": 4.0, "right": 8.0, "bottom": 4.0, "left": 8.0 },
        "fill": { "type": "solid", "color": "accent" },
        "radius": 4.0,
        "child": {
            "type": "text",
            "textStyle": "small",
            "color": "onAccent",
            "runs": [{ "type": "text", "text": "HERMETIC" }]
        }
    });

    json!({
        "type": "page",
        "id": "cover",
        "size": { "width": 792.0, "height": 612.0 },
        "pageNumber": "A-1",
        "bookmark": "Executive Cover",
        "fill": {
            "type": "linearGradient",
            "start": { "x": 0.0, "y": 0.0 },
            "end": { "x": 1.0, "y": 1.0 },
            "stops": [
                { "offset": 0.0, "color": "bg" },
                { "offset": 1.0, "color": "surface" }
            ]
        },
        "root": {
            "type": "layer",
            "label": "cover-layer",
            "children": [
                {
                    "align": "stretch",
                    "valign": "stretch",
                    "inset": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "node": hero_card
                },
                {
                    "align": "end",
                    "valign": "start",
                    "inset": { "top": 32.0, "right": 36.0, "bottom": 32.0, "left": 36.0 },
                    "node": corner_badge
                }
            ]
        }
    })
}

fn build_exhibit_page(include_svg: bool) -> Value {
    let fourth_grid_cell = if include_svg {
        json!({
            "type": "box",
            "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
            "fill": { "type": "solid", "color": "surface" },
            "child": {
                "type": "image",
                "key": "diagram_svg",
                "fit": "contain",
                "label": "svg-diagram"
            }
        })
    } else {
        json!({
            "type": "box",
            "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
            "fill": { "type": "solid", "color": "surface" },
            "child": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Raster-only build slot" }]
            }
        })
    };

    let media_grid = json!({
        "type": "grid",
        "columns": [
            { "type": "fr", "weight": 1.0 },
            { "type": "fr", "weight": 1.0 }
        ],
        "rows": [
            { "type": "pt", "value": 150.0 },
            { "type": "pt", "value": 150.0 }
        ],
        "colGap": 12.0,
        "rowGap": 12.0,
        "align": "stretch",
        "valign": "stretch",
        "label": "media-grid",
        "children": [
            {
                "node": {
                    "type": "box",
                    "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
                    "fill": { "type": "solid", "color": "surface" },
                    "child": {
                        "type": "image",
                        "key": "photo_png",
                        "fit": "contain",
                        "label": "png-photo"
                    }
                }
            },
            {
                "node": {
                    "type": "box",
                    "radius": 8.0,
                    "clip": true,
                    "child": {
                        "type": "image",
                        "key": "photo_jpeg_exif6",
                        "fit": "cover",
                        "label": "jpeg-exif6"
                    }
                }
            },
            {
                "node": {
                    "type": "box",
                    "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
                    "fill": { "type": "solid", "color": "surface" },
                    "child": {
                        "type": "image",
                        "key": "photo_webp",
                        "fit": "fill",
                        "label": "webp-photo"
                    }
                }
            },
            { "node": fourth_grid_cell }
        ]
    });

    let back_link_wrapper = json!({
        "type": "box",
        "padding": { "top": 4.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
        "child": {
            "type": "text",
            "textStyle": "body",
            "runs": [
                { "type": "text", "text": "Back to " },
                {
                    "type": "link",
                    "href": "#cover",
                    "runs": [
                        { "type": "text", "text": "Cover (" },
                        { "type": "pageRef", "targetId": "cover" },
                        { "type": "text", "text": ")" }
                    ]
                }
            ]
        }
    });

    json!({
        "type": "page",
        "id": "exhibit",
        "bookmark": "Visual Exhibits",
        "root": {
            "type": "box",
            "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
            "child": {
                "type": "stack",
                "gap": 14.0,
                "align": "stretch",
                "children": [
                    { "node": back_link_wrapper },
                    { "node": media_grid }
                ]
            }
        }
    })
}

fn build_rich_spec(include_svg: bool) -> Value {
    json!({
        "metadata": {
            "title": "f10 WASM Parity Report",
            "author": "f10-wasm",
            "subject": "Native vs WASM Determinism",
            "keywords": ["f10", "wasm", "parity"]
        },
        "defaultPageSize": { "width": 595.0, "height": 842.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            build_cover_page(),
            build_exhibit_page(include_svg)
        ]
    })
}

#[cfg(feature = "pptx")]
fn write_pptx_fixture(
    dir: &Path,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let spec_json = serde_json::to_string(&build_pptx_spec(cfg!(feature = "svg")))?;
    let compiled = compile(&spec_json, fonts, images)?;

    if !compiled.diagnostics().is_empty() {
        return Err(format!(
            "pptx parity fixture unexpectedly produced diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }

    let pptx = compiled.emit_pptx(&PptxOptions::default())?;
    let mut font_map = IndexMap::new();
    font_map.insert("Instrument Sans".to_owned(), "Arial".to_owned());
    font_map.insert("JetBrains Mono".to_owned(), "Consolas".to_owned());
    let mapped_options = PptxOptions { font_map };
    let mapped_options_json = serde_json::to_string(&mapped_options)?;
    let pptx_mapped = compiled.emit_pptx(&mapped_options)?;
    if pptx == pptx_mapped {
        return Err("pptx parity fixture must distinguish default vs fontMap PPTX output".into());
    }

    fs::write(dir.join("spec.json"), &spec_json)?;
    fs::write(dir.join("output.pptx"), &pptx)?;
    fs::write(dir.join("mapped_options.json"), &mapped_options_json)?;
    fs::write(dir.join("output_mapped.pptx"), &pptx_mapped)?;

    #[cfg(feature = "raster")]
    {
        let exhibit = PageSelector::Id("exhibit".to_owned());
        write_raster_oracle(
            dir,
            &compiled,
            "raster_exhibit_scale1",
            &exhibit,
            &RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            },
        )?;
        write_raster_oracle(
            dir,
            &compiled,
            "raster_exhibit_canvas",
            &exhibit,
            &RasterOptions {
                size: RasterSize::Canvas {
                    width: 800,
                    height: 450,
                },
            },
        )?;
    }

    Ok(())
}

fn build_chart_themes() -> Value {
    let mut themes = standard_themes();
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["accent", "ink", "muted"],
        "actualColor": "accent",
        "forecastColor": "muted",
        "positiveColor": "accent",
        "negativeColor": "ink",
        "mutedBarColor": "border",
        "axisColor": "ink",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "surface",
        "legendCardFill": "bg",
        "legendCardBorder": "border",
        "calloutFill": "surface",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 220.0, "shortHeight": 140.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": {
                "tickSize": 8.0,
                "axisLabelSize": 8.5,
                "valueSize": 8.0,
                "legendSize": 8.0
            },
            "compact": {
                "tickSize": 7.0,
                "axisLabelSize": 7.5,
                "valueSize": 7.0,
                "legendSize": 7.0
            }
        }
    });
    if let Some(light) = themes.get_mut("light").and_then(Value::as_object_mut) {
        light.insert("chart".to_owned(), chart_theme);
    }
    themes
}

fn build_charts_parity_spec() -> Value {
    let cell = |col: u32, row: u32, id: &str, spec: Value| -> Value {
        json!({
            "col": col,
            "row": row,
            "node": {
                "type": "box",
                "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                "fill": { "type": "solid", "color": "surface" },
                "radius": 6.0,
                "child": {
                    "type": "chart",
                    "id": id,
                    "spec": spec
                }
            }
        })
    };

    let hbars = json!({
        "type": "horizontalBars",
        "categories": ["Cloud", "Platform", "Services"],
        "values": [420.0, 285.0, -45.0],
        "colorMode": "bySign",
        "valueFmt": "${:,.0f}M"
    });
    let ghbars = json!({
        "type": "groupedHorizontalBars",
        "categories": ["EMEA", "APAC", "AMER"],
        "series": [
            { "name": "FY24", "values": [120.0, 95.0, 180.0] },
            { "name": "FY25", "values": [145.0, 130.0, 215.0] }
        ],
        "valueFmt": "{:,.0f}"
    });
    let shbars = json!({
        "type": "stackedHorizontalBars",
        "categories": ["Q1", "Q2", "Q3"],
        "series": [
            { "name": "Core", "values": [80.0, 95.0, 110.0] },
            { "name": "Add-on", "values": [35.0, 40.0, 50.0] }
        ],
        "segmentLabels": "fit",
        "valueFmt": "{:,.0f}"
    });
    let ffield = json!({
        "type": "footballField",
        "ranges": [
            { "label": "DCF", "low": 42.0, "high": 58.0, "midpoint": 50.0 },
            { "label": "Comps", "low": 38.0, "high": 52.0, "midpoint": 45.0 },
            { "label": "LBO", "low": 36.0, "high": 49.0 }
        ],
        "valueFmt": "${:,.0f}"
    });
    let scatter_logx = json!({
        "type": "scatter",
        "xScale": "log10",
        "xAxisLabel": "Scale (log10)",
        "yAxisLabel": "Margin",
        "series": [
            {
                "name": "Tier A",
                "points": [
                    { "x": 10.0, "y": 14.0, "label": "A1" },
                    { "x": 100.0, "y": 24.0, "label": "A2" },
                    { "x": 1000.0, "y": 32.0, "label": "A3" }
                ]
            },
            {
                "name": "Tier B",
                "points": [
                    { "x": 25.0, "y": 10.0 },
                    { "x": 250.0, "y": 19.0 }
                ]
            }
        ]
    });
    let xylines_logy = json!({
        "type": "xyLines",
        "yScale": "log10",
        "xAxisLabel": "Year",
        "yAxisLabel": "ARR (log10)",
        "endLabels": "name",
        "series": [
            {
                "name": "Base",
                "points": [
                    { "x": 1.0, "y": 10.0 },
                    { "x": 2.0, "y": 45.0 },
                    { "x": 3.0, "y": 220.0 },
                    { "x": 4.0, "y": 950.0 }
                ]
            },
            {
                "name": "Upside",
                "points": [
                    { "x": 1.0, "y": 12.0 },
                    { "x": 2.0, "y": 90.0 },
                    { "x": 3.0, "y": 540.0 },
                    { "x": 4.0, "y": 2400.0 }
                ]
            }
        ]
    });

    let children = vec![
        cell(0, 0, "chart-hbars", hbars),
        cell(1, 0, "chart-ghbars", ghbars),
        cell(2, 0, "chart-shbars", shbars),
        cell(0, 1, "chart-ffield", ffield),
        cell(1, 1, "chart-scatter-logx", scatter_logx),
        cell(2, 1, "chart-xylines-logy", xylines_logy),
    ];

    json!({
        "metadata": {
            "title": "f10 WASM Charts Parity Matrix",
            "author": "f10-wasm"
        },
        "defaultPageSize": { "width": 960.0, "height": 600.0 },
        "themes": build_chart_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "charts-parity",
                "fill": { "type": "solid", "color": "bg" },
                "root": {
                    "type": "box",
                    "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                    "child": {
                        "type": "grid",
                        "columns": [
                            { "type": "fr", "weight": 1.0 },
                            { "type": "fr", "weight": 1.0 },
                            { "type": "fr", "weight": 1.0 }
                        ],
                        "rows": [
                            { "type": "pt", "value": 272.0 },
                            { "type": "pt", "value": 272.0 }
                        ],
                        "colGap": 16.0,
                        "rowGap": 16.0,
                        "align": "stretch",
                        "valign": "stretch",
                        "children": children
                    }
                }
            }
        ]
    })
}

fn write_charts_parity_fixture(dir: &Path, fonts: &FontSet) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    let spec_json = serde_json::to_string(&build_charts_parity_spec())?;
    let empty_images = ImageAssets::new();
    let compiled = compile(&spec_json, fonts, &empty_images)?;

    if !compiled.diagnostics().is_empty() {
        return Err(format!(
            "charts_parity fixture unexpectedly produced diagnostics: {:?}",
            compiled.diagnostics()
        )
        .into());
    }

    fs::write(dir.join("spec.json"), &spec_json)?;
    fs::write(
        dir.join("diagnostics.json"),
        serde_json::to_string(compiled.diagnostics())?,
    )?;
    fs::write(
        dir.join("summary.json"),
        serde_json::to_string(&compiled.summary())?,
    )?;
    fs::write(
        dir.join("targets.json"),
        serde_json::to_string(&compiled.targets())?,
    )?;
    fs::write(dir.join("output.pdf"), compiled.emit_pdf()?)?;

    #[cfg(feature = "pptx")]
    {
        fs::write(
            dir.join("output.pptx"),
            compiled.emit_pptx(&PptxOptions::default())?,
        )?;
    }

    #[cfg(feature = "raster")]
    {
        let p1 = PageSelector::Number(NonZeroU32::MIN);
        write_raster_oracle(
            dir,
            &compiled,
            "raster_scale1",
            &p1,
            &RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            },
        )?;
    }

    Ok(())
}

#[cfg(feature = "pptx")]
fn build_pptx_exhibit_page(include_svg: bool) -> Value {
    let fourth_grid_cell = if include_svg {
        json!({
            "type": "box",
            "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
            "fill": { "type": "solid", "color": "surface" },
            "child": {
                "type": "image",
                "key": "diagram_svg",
                "fit": "contain",
                "label": "svg-diagram"
            }
        })
    } else {
        json!({
            "type": "box",
            "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
            "fill": { "type": "solid", "color": "surface" },
            "child": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Raster-only build slot" }]
            }
        })
    };

    let media_grid = json!({
        "type": "grid",
        "columns": [
            { "type": "fr", "weight": 1.0 },
            { "type": "fr", "weight": 1.0 }
        ],
        "rows": [
            { "type": "pt", "value": 140.0 },
            { "type": "pt", "value": 140.0 }
        ],
        "colGap": 12.0,
        "rowGap": 12.0,
        "align": "stretch",
        "valign": "stretch",
        "label": "media-grid",
        "children": [
            {
                "node": {
                    "type": "box",
                    "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
                    "fill": { "type": "solid", "color": "surface" },
                    "child": {
                        "type": "image",
                        "key": "photo_png",
                        "fit": "contain",
                        "label": "png-photo"
                    }
                }
            },
            {
                "node": {
                    "type": "box",
                    "radius": 8.0,
                    "clip": true,
                    "child": {
                        "type": "image",
                        "key": "photo_jpeg_exif6",
                        "fit": "cover",
                        "label": "jpeg-exif6"
                    }
                }
            },
            {
                "node": {
                    "type": "box",
                    "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
                    "fill": { "type": "solid", "color": "surface" },
                    "child": {
                        "type": "image",
                        "key": "photo_webp",
                        "fit": "fill",
                        "label": "webp-photo"
                    }
                }
            },
            { "node": fourth_grid_cell }
        ]
    });

    let revenue_chart = json!({
        "type": "box",
        "height": 292.0,
        "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
        "fill": { "type": "solid", "color": "surface" },
        "radius": 6.0,
        "child": {
            "type": "chart",
            "label": "revenue-chart",
            "spec": {
                "type": "timelineBars",
                "categories": ["FY23", "FY24", "FY25"],
                "values": [1240.0, 1550.0, 1900.0],
                "forecastStart": 2,
                "valueFmt": "${:,.0f}M"
            }
        }
    });

    json!({
        "type": "page",
        "id": "exhibit",
        "bookmark": "Visual Exhibits",
        "root": {
            "type": "box",
            "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
            "child": {
                "type": "stack",
                "gap": 14.0,
                "align": "stretch",
                "children": [
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [
                                { "type": "text", "text": "Back to " },
                                {
                                    "type": "link",
                                    "href": "#cover",
                                    "runs": [
                                        { "type": "text", "text": "Cover (" },
                                        { "type": "pageRef", "targetId": "cover" },
                                        { "type": "text", "text": ")" }
                                    ]
                                }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "row",
                            "gap": 16.0,
                            "valign": "start",
                            "children": [
                                { "size": { "type": "flex", "weight": 1.0 }, "node": media_grid },
                                { "size": { "type": "flex", "weight": 1.0 }, "node": revenue_chart }
                            ]
                        }
                    }
                ]
            }
        }
    })
}

#[cfg(feature = "pptx")]
fn build_pptx_spec(include_svg: bool) -> Value {
    json!({
        "metadata": {
            "title": "f10 WASM PPTX Parity Deck",
            "author": "f10-wasm",
            "subject": "Native vs WASM PPTX Determinism",
            "keywords": ["f10", "wasm", "pptx", "parity"]
        },
        "defaultPageSize": { "width": 792.0, "height": 612.0 },
        "themes": build_chart_themes(),
        "defaultTheme": "light",
        "pages": [
            build_cover_page(),
            build_pptx_exhibit_page(include_svg)
        ]
    })
}

fn build_failing_spec() -> Value {
    json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "broken",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "stack",
                        "gap": 8.0,
                        "align": "stretch",
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "width": 120.0,
                                    "height": 14.0,
                                    "label": "overflow-box",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{
                                            "type": "text",
                                            "text": "This paragraph intentionally overflows a narrow fourteen point fixed height container across multiple lines."
                                        }]
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "label": "missing-glyph-text",
                                    "runs": [{ "type": "text", "text": "Unmapped CJK: \u{4E2D}\u{6587}" }]
                                }
                            },
                            {
                                "node": {
                                    "type": "layer",
                                    "label": "unbounded-layer",
                                    "children": [
                                        {
                                            "node": {
                                                "type": "text",
                                                "textStyle": "body",
                                                "runs": [{ "type": "text", "text": "Inside unbounded height" }]
                                            }
                                        }
                                    ]
                                }
                            },
                            {
                                "node": {
                                    "type": "grid",
                                    "columns": [
                                        { "type": "fr", "weight": 1.0 },
                                        { "type": "fr", "weight": 1.0 }
                                    ],
                                    "rows": [
                                        { "type": "pt", "value": 30.0 }
                                    ],
                                    "label": "broken-grid",
                                    "children": [
                                        {
                                            "col": 0,
                                            "row": 0,
                                            "node": {
                                                "type": "text",
                                                "textStyle": "small",
                                                "runs": [{ "type": "text", "text": "A" }]
                                            }
                                        },
                                        {
                                            "col": 0,
                                            "row": 0,
                                            "node": {
                                                "type": "text",
                                                "textStyle": "small",
                                                "runs": [{ "type": "text", "text": "B" }]
                                            }
                                        },
                                        {
                                            "col": 2,
                                            "row": 0,
                                            "node": {
                                                "type": "text",
                                                "textStyle": "small",
                                                "runs": [{ "type": "text", "text": "OOB" }]
                                            }
                                        }
                                    ]
                                }
                            }
                        ]
                    }
                }
            }
        ]
    })
}

fn build_single_image_spec(key: &str) -> Value {
    json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "img-page",
                "root": {
                    "type": "image",
                    "key": key,
                    "fit": "contain"
                }
            }
        ]
    })
}

fn make_png_rgb(width: u32, height: u32) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        let mut pixels = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.push(((x * 37 + 16) % 256) as u8);
                pixels.push(((y * 53 + 32) % 256) as u8);
                pixels.push((((x + y) * 29 + 64) % 256) as u8);
            }
        }
        writer.write_image_data(&pixels)?;
    }
    Ok(out)
}

fn make_webp_rgb(width: u32, height: u32) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.push(((x * 23 + 40) % 256) as u8);
            pixels.push(((y * 47 + 80) % 256) as u8);
            pixels.push(140);
        }
    }
    let mut out = Vec::new();
    image_webp::WebPEncoder::new(&mut out).encode(
        &pixels,
        width,
        height,
        image_webp::ColorType::Rgb8,
    )?;
    Ok(out)
}

fn make_jpeg_with_orientation6(width: u16, height: u16) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut tiff = Vec::with_capacity(26);
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42_u16.to_le_bytes());
    tiff.extend_from_slice(&8_u32.to_le_bytes());
    tiff.extend_from_slice(&1_u16.to_le_bytes());
    tiff.extend_from_slice(&0x0112_u16.to_le_bytes());
    tiff.extend_from_slice(&3_u16.to_le_bytes());
    tiff.extend_from_slice(&1_u32.to_le_bytes());
    tiff.extend_from_slice(&6_u16.to_le_bytes());
    tiff.extend_from_slice(&0_u16.to_le_bytes());
    tiff.extend_from_slice(&0_u32.to_le_bytes());

    let mut out = Vec::new();
    out.extend_from_slice(&[0xFF, 0xD8]);

    let seg_len = u16::try_from(2 + 6 + tiff.len())?;
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&seg_len.to_be_bytes());
    out.extend_from_slice(b"Exif\x00\x00");
    out.extend_from_slice(&tiff);

    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00]);
    out.extend_from_slice(&[16_u8; 64]);

    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08]);
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&[0x01, 0x01, 0x11, 0x00]);

    out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x00]);
    out.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.push(0x00);

    out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x10]);
    out.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.push(0x00);

    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);

    let mcu_cols = usize::from(width).div_ceil(8);
    let mcu_rows = usize::from(height).div_ceil(8);
    let total_zero_bits = mcu_cols * mcu_rows * 2;
    let full_zero_bytes = total_zero_bits / 8;
    let rem_zero_bits = total_zero_bits % 8;
    out.extend(std::iter::repeat_n(0x00_u8, full_zero_bytes));
    if rem_zero_bits > 0 {
        let pad_ones = (1_u8 << (8 - rem_zero_bits)) - 1;
        out.push(pad_ones);
    }

    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

fn make_svg_with_text() -> Vec<u8> {
    br##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80" viewBox="0 0 160 80">
  <rect x="4" y="4" width="152" height="72" rx="8" fill="#e0f2fe" stroke="#0284c7" stroke-width="2"/>
  <circle cx="24" cy="40" r="10" fill="#2563eb"/>
  <text x="44" y="44" font-family="Instrument Sans" font-size="12" fill="#111827">WASM Parity</text>
</svg>"##
        .to_vec()
}

fn sfnt_checksum(data: &[u8]) -> u32 {
    let (chunks, rem) = data.as_chunks::<4>();
    let mut sum = 0_u32;
    for chunk in chunks {
        sum = sum.wrapping_add(u32::from_be_bytes(*chunk));
    }
    if !rem.is_empty() {
        let mut tail = [0_u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

fn read_be_u16(bytes: &[u8], offset: usize) -> Result<u16, Box<dyn Error>> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or("SFNT u16 offset out of bounds")?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Result<u32, Box<dyn Error>> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or("SFNT u32 offset out of bounds")?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

type SfntTable = ([u8; 4], Vec<u8>);

fn read_sfnt_tables(font_bytes: &[u8]) -> Result<([u8; 4], Vec<SfntTable>), Box<dyn Error>> {
    let ver = font_bytes
        .get(0..4)
        .ok_or("SFNT header shorter than 4 bytes")?;
    let version = [ver[0], ver[1], ver[2], ver[3]];
    let num_tables = usize::from(read_be_u16(font_bytes, 4)?);
    let mut tables = Vec::with_capacity(num_tables);
    for idx in 0..num_tables {
        let rec = 12 + idx * 16;
        let tag_slice = font_bytes
            .get(rec..rec + 4)
            .ok_or("SFNT record tag out of bounds")?;
        let tag = [tag_slice[0], tag_slice[1], tag_slice[2], tag_slice[3]];
        let offset = usize::try_from(read_be_u32(font_bytes, rec + 8)?)?;
        let length = usize::try_from(read_be_u32(font_bytes, rec + 12)?)?;
        let data = font_bytes
            .get(offset..offset + length)
            .ok_or("SFNT table body out of bounds")?
            .to_vec();
        tables.push((tag, data));
    }
    Ok((version, tables))
}

fn build_sfnt(
    sfnt_version: [u8; 4],
    mut tables: Vec<SfntTable>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    tables.sort_by_key(|(tag, _)| *tag);
    let num_tables = u16::try_from(tables.len())?;
    let entry_selector = u16::try_from(num_tables.ilog2())?;
    let search_range = (1_u16 << entry_selector) * 16;
    let range_shift = num_tables * 16 - search_range;

    let mut out = Vec::new();
    out.extend_from_slice(&sfnt_version);
    out.extend_from_slice(&num_tables.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&range_shift.to_be_bytes());

    let dir_start = out.len();
    out.resize(dir_start + tables.len() * 16, 0);

    let mut head_offset = None;
    for (idx, (tag, data)) in tables.iter_mut().enumerate() {
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
        if tag == b"head" && data.len() >= 12 {
            data[8..12].fill(0);
            head_offset = Some(out.len());
        }
        let offset = u32::try_from(out.len())?;
        let length = u32::try_from(data.len())?;
        let checksum = sfnt_checksum(data);
        out.extend_from_slice(data);

        let rec = dir_start + idx * 16;
        out[rec..rec + 4].copy_from_slice(tag);
        out[rec + 4..rec + 8].copy_from_slice(&checksum.to_be_bytes());
        out[rec + 8..rec + 12].copy_from_slice(&offset.to_be_bytes());
        out[rec + 12..rec + 16].copy_from_slice(&length.to_be_bytes());
    }

    if let Some(head_off) = head_offset {
        let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(sfnt_checksum(&out));
        out[head_off + 8..head_off + 12].copy_from_slice(&adjustment.to_be_bytes());
    }

    Ok(out)
}

const VARIATION_TABLE_TAGS: &[[u8; 4]] = &[
    *b"fvar", *b"gvar", *b"HVAR", *b"MVAR", *b"VVAR", *b"avar", *b"STAT", *b"cvar",
];

fn strip_variation_tables(tables: &mut Vec<SfntTable>) {
    tables.retain(|(tag, _)| !VARIATION_TABLE_TAGS.contains(tag));
}

fn build_static_ttf(font_bytes: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let (version, mut tables) = read_sfnt_tables(font_bytes)?;
    strip_variation_tables(&mut tables);
    build_sfnt(version, tables)
}

fn inject_fvar_wght(font_bytes: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let (version, mut tables) = read_sfnt_tables(font_bytes)?;
    strip_variation_tables(&mut tables);

    let mut fvar = Vec::with_capacity(36);
    fvar.extend_from_slice(&1_u16.to_be_bytes());
    fvar.extend_from_slice(&0_u16.to_be_bytes());
    fvar.extend_from_slice(&16_u16.to_be_bytes());
    fvar.extend_from_slice(&2_u16.to_be_bytes());
    fvar.extend_from_slice(&1_u16.to_be_bytes());
    fvar.extend_from_slice(&20_u16.to_be_bytes());
    fvar.extend_from_slice(&0_u16.to_be_bytes());
    fvar.extend_from_slice(&8_u16.to_be_bytes());
    fvar.extend_from_slice(b"wght");
    fvar.extend_from_slice(&(100_u32 << 16).to_be_bytes());
    fvar.extend_from_slice(&(400_u32 << 16).to_be_bytes());
    fvar.extend_from_slice(&(900_u32 << 16).to_be_bytes());
    fvar.extend_from_slice(&0_u16.to_be_bytes());
    fvar.extend_from_slice(&256_u16.to_be_bytes());

    tables.push((*b"fvar", fvar));
    build_sfnt(version, tables)
}

fn build_renamed_font(
    font_bytes: &[u8],
    family: &str,
    postscript: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let (version, mut tables) = read_sfnt_tables(font_bytes)?;
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name");

    let full = format!("{family} Regular");
    let entries: [(u16, &str); 4] = [
        (1, family),
        (2, "Regular"),
        (4, full.as_str()),
        (6, postscript),
    ];

    let mut string_storage = Vec::new();
    let mut records = Vec::with_capacity(entries.len());
    for (name_id, value) in entries {
        let offset = u16::try_from(string_storage.len())?;
        let encoded: Vec<u8> = value.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let length = u16::try_from(encoded.len())?;
        string_storage.extend_from_slice(&encoded);
        records.push((name_id, length, offset));
    }

    let count = u16::try_from(records.len())?;
    let storage_offset = u16::try_from(6 + records.len() * 12)?;
    let mut name_table = Vec::with_capacity(usize::from(storage_offset) + string_storage.len());
    name_table.extend_from_slice(&0_u16.to_be_bytes());
    name_table.extend_from_slice(&count.to_be_bytes());
    name_table.extend_from_slice(&storage_offset.to_be_bytes());
    for (name_id, length, offset) in records {
        name_table.extend_from_slice(&3_u16.to_be_bytes());
        name_table.extend_from_slice(&1_u16.to_be_bytes());
        name_table.extend_from_slice(&0x0409_u16.to_be_bytes());
        name_table.extend_from_slice(&name_id.to_be_bytes());
        name_table.extend_from_slice(&length.to_be_bytes());
        name_table.extend_from_slice(&offset.to_be_bytes());
    }
    name_table.extend_from_slice(&string_storage);

    tables.push((*b"name", name_table));
    build_sfnt(version, tables)
}
