//! Unit tests for low-level raster painting, clip masking, opacity isolation,
//! EXIF `1..=8` orientation parity, SVG viewport/clip masking, and multi-script typography.

use std::num::NonZeroU32;

use f10_fonts::DEFAULT_LATIN_FONTS;
use indexmap::IndexMap;
use serde_json::{Value, json};
use tiny_skia::{Color, Mask, PathBuilder, PathSegment, Pixmap, Transform};

use super::chart::{ChartRasterContext, paint_chart_scene};
use super::morph::{
    CrossfadeSide, CrossfadeSides, OffscreenCrossfadeSpec, crossfade_weights_u32,
    render_offscreen_crossfade,
};
use super::paint::{
    MaskPool, RenderTarget, build_premultiplied_pixmap, paint_box_stroke,
    resolve_emphasis_fill_blend, rounded_rect_path,
};
use super::stroke::{
    DashedPathCache, append_revealed_subpath, parse_path, stroke_path_with_reveal,
};
use super::table_rows_share_split_transform;
use super::text::{GlyphOutlineCache, paint_paragraph};
use crate::charts::tag::ChartChromeKind;
use crate::charts::{
    ChartClipState, ChartCompactMode, ChartPrimitive, ChartScene, ChartTag, ChartText,
    ChartTextAnchor, ChartTextBaseline, ChartViewport,
};
use crate::compile;
use crate::compiler::bind::{
    BoundBoxStroke, BoundFill, BoundGradientStop, BoundRunStyle, BoundStrokeSide, FontStackId,
};
use crate::compiler::emit::frame::{
    EmphasisFillBlend, MorphPair, Transform2D, TransformAnchor, ValidatedMorphOverrides,
    ValidatedTableOverrides, ValidatedTargetOverride, validate_morph_overrides,
};
use crate::compiler::emit::{RasterOptions, RasterSize, StrokeReveal};
use crate::compiler::ingest::ValidatedGradientPoint;
use crate::compiler::inspect::PageSelector;
use crate::error::ErrorCode;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect};
use crate::id::NodeId;
use crate::images::{ImageAssets, decode_jpeg_pixels};
use crate::spec::{Rgba, StrokeStyle};
use crate::test_support::font_fixtures::{
    StaticTtfSpec, build_format4_cmap, build_sfnt, build_static_ttf, build_synthetic_cjk_font,
    build_utf16_name_table, pack_ttc, read_sfnt_tables, strip_variation_tables,
};
use crate::test_support::image_fixtures::{JpegColorMode, TiffByteOrder, make_asymmetric_jpeg};
use crate::text::{ShapedGlyph, ShapedGlyphRun, ShapedLine, ShapedLinkSpan, ShapedParagraph};

fn latin_fonts() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    fonts
}

fn page1() -> PageSelector {
    PageSelector::Number(NonZeroU32::new(1).unwrap())
}

fn pixel_at(frame: &crate::raster::RasterFrame, x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * frame.width() + x) * 4) as usize;
    let p = frame.pixels();
    [p[idx], p[idx + 1], p[idx + 2], p[idx + 3]]
}

fn assert_all_opaque(frame: &crate::raster::RasterFrame) {
    assert_eq!(
        frame.pixels().len(),
        (frame.width() as usize) * (frame.height() as usize) * 4
    );
    assert!(
        frame
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| px[3] == 255),
        "every pixel in a rendered RasterFrame must have alpha == 255"
    );
}

fn minimal_theme() -> Value {
    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "ink": "#111827",
                "red": "#ff0000",
                "blue": "#0000ff",
                "green": "#00ff00"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "serif": ["Newsreader"]
            },
            "textStyles": {
                "body": {
                    "fontRole": "sans",
                    "size": 14.0,
                    "weight": 400,
                    "leading": 18.0,
                    "color": "ink"
                },
                "bold": {
                    "fontRole": "sans",
                    "size": 14.0,
                    "weight": 700,
                    "leading": 18.0,
                    "color": "ink"
                },
                "serifDisplay": {
                    "fontRole": "serif",
                    "size": 28.0,
                    "weight": 400,
                    "leading": 32.0,
                    "color": "ink"
                }
            },
            "tableStyles": {}
        }
    })
}

fn count_non_white_pixels(frame: &crate::raster::RasterFrame) -> usize {
    frame
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] < 250 || px[1] < 250 || px[2] < 250)
        .count()
}

#[test]
fn opaque_alpha_and_gradients_render_accurately() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 50.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "fill": {
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [
                    { "offset": 0.0, "color": "#ff000080" },
                    { "offset": 1.0, "color": "#0000ff80" }
                ]
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let frame = session.render_frame(&page1(), None).unwrap();
    assert_eq!((frame.width(), frame.height()), (100, 50));
    assert_all_opaque(&frame);

    let left = pixel_at(&frame, 1, 25);
    let mid = pixel_at(&frame, 50, 25);
    let right = pixel_at(&frame, 98, 25);
    // Semi-transparent red over white -> high R (~255), mid G/B (~128).
    assert!(left[0] > 240 && left[1] > 100 && left[1] < 160 && left[2] > 100 && left[2] < 160);
    // Semi-transparent blue over white -> high B (~255), mid R/G (~128).
    assert!(right[2] > 240 && right[0] > 100 && right[0] < 160 && right[1] > 100 && right[1] < 160);
    // Midpoint transitions smoothly between left and right.
    assert!(mid[0] > right[0] && mid[2] > left[2]);
}

#[test]
fn rounded_box_clip_masks_corners_while_preserving_center() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 100.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 100.0,
                "height": 100.0,
                "radius": 30.0,
                "clip": true,
                "child": {
                    "type": "box",
                    "width": 100.0,
                    "height": 100.0,
                    "fill": { "type": "solid", "color": "#ff0000" }
                }
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let frame = session.render_frame(&page1(), None).unwrap();
    assert_all_opaque(&frame);
    // Corners outside the 30pt radius must stay pure white.
    assert_eq!(pixel_at(&frame, 1, 1), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&frame, 98, 1), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&frame, 1, 98), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&frame, 98, 98), [255, 255, 255, 255]);
    // Center is solid red.
    assert_eq!(pixel_at(&frame, 50, 50), [255, 0, 0, 255]);
}

#[test]
fn isolated_box_opacity_prevents_overlapping_child_bleedthrough_and_zero_emits_no_ink() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Two overlapping opaque children (red under blue) inside an `opacity: 0.5` box.
    // With proper group isolation, blue completely covers red inside the offscreen layer,
    // so the overlap pixel blends pure blue (#0000ff) at 0.5 over white -> (~128, ~128, 255).
    // Without isolation (naively multiplying each child's alpha), red would bleed through!
    let spec = json!({
        "defaultPageSize": { "width": 120.0, "height": 60.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "row",
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "width": 60.0,
                            "height": 60.0,
                            "opacity": 0.5,
                            "child": {
                                "type": "layer",
                                "children": [
                                    {
                                        "align": "stretch",
                                        "valign": "stretch",
                                        "node": {
                                            "type": "box",
                                            "fill": { "type": "solid", "color": "#ff0000" }
                                        }
                                    },
                                    {
                                        "align": "stretch",
                                        "valign": "stretch",
                                        "node": {
                                            "type": "box",
                                            "radius": 12.0,
                                            "clip": true,
                                            "fill": { "type": "solid", "color": "#0000ff" },
                                            "child": {
                                                "type": "box",
                                                "width": 60.0,
                                                "height": 60.0,
                                                "fill": { "type": "solid", "color": "#0000ff" }
                                            }
                                        }
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 60.0,
                            "height": 60.0,
                            "opacity": 0.0,
                            "fill": { "type": "solid", "color": "#111827" }
                        }
                    }
                ]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let frame = session.render_frame(&page1(), None).unwrap();
    assert_all_opaque(&frame);

    // Overlap center at (30, 30): pure blue at 0.5 over white -> R == G (~128), B == 255.
    let center = pixel_at(&frame, 30, 30);
    assert_eq!(center[2], 255);
    assert!(
        (i16::from(center[0]) - i16::from(center[1])).abs() <= 1,
        "isolated opacity must not bleed underlying red through opaque blue: got {center:?}"
    );
    assert!(
        (124..=132).contains(&center[0]),
        "expected ~50% blended channel ~128, got {center:?}"
    );

    // Corner inside the first box outside the nested rounded clip shows 50% red over white.
    let red_corner = pixel_at(&frame, 1, 1);
    assert_eq!(red_corner[0], 255);
    assert!((124..=132).contains(&red_corner[1]));
    assert!((124..=132).contains(&red_corner[2]));

    // Second box with `opacity: 0.0` emits zero ink (stays pure white).
    assert_eq!(pixel_at(&frame, 90, 30), [255, 255, 255, 255]);
}

#[test]
fn exif_orientations_1_through_8_place_corner_colors_identically() {
    let fonts = latin_fonts();
    // Raw 24x16 RGB asymmetric JPEG has 4 distinct corner colors (TL, TR, BL, BR).
    let raw_baseline = make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Big, 1);
    let raw_decoded = decode_jpeg_pixels(&raw_baseline).unwrap();
    let raw_px = |x: usize, y: usize| -> [u8; 3] {
        let off = (y * 24 + x) * 3;
        [
            raw_decoded.pixels[off],
            raw_decoded.pixels[off + 1],
            raw_decoded.pixels[off + 2],
        ]
    };
    let raw_tl = raw_px(2, 2);
    let raw_tr = raw_px(21, 2);
    let raw_bl = raw_px(2, 13);
    let raw_br = raw_px(21, 13);

    // Expected rendered (TL, TR, BL, BR) corners for EXIF orientations 1..=8.
    let expected_by_orientation: [(u16, f64, f64, [[u8; 3]; 4]); 8] = [
        (1, 24.0, 16.0, [raw_tl, raw_tr, raw_bl, raw_br]),
        (2, 24.0, 16.0, [raw_tr, raw_tl, raw_br, raw_bl]),
        (3, 24.0, 16.0, [raw_br, raw_bl, raw_tr, raw_tl]),
        (4, 24.0, 16.0, [raw_bl, raw_br, raw_tl, raw_tr]),
        (5, 16.0, 24.0, [raw_tl, raw_bl, raw_tr, raw_br]),
        (6, 16.0, 24.0, [raw_bl, raw_tl, raw_br, raw_tr]),
        (7, 16.0, 24.0, [raw_br, raw_tr, raw_bl, raw_tl]),
        (8, 16.0, 24.0, [raw_tr, raw_br, raw_tl, raw_bl]),
    ];

    for (ori, page_w, page_h, expected_corners) in expected_by_orientation {
        let jpeg = make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Little, ori);
        let mut images = ImageAssets::new();
        images.insert("photo", jpeg);
        let spec = json!({
            "defaultPageSize": { "width": page_w, "height": page_h },
            "themes": minimal_theme(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "image",
                    "key": "photo",
                    "fit": "fill"
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
        let mut session = compiled
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 2.0 },
            })
            .unwrap();
        let frame = session.render_frame(&page1(), None).unwrap();
        assert_all_opaque(&frame);

        let w = frame.width();
        let h = frame.height();
        let sample_pts = [(4, 4), (w - 5, 4), (4, h - 5), (w - 5, h - 5)];
        for (idx, ((sx, sy), expected)) in sample_pts.into_iter().zip(expected_corners).enumerate()
        {
            let actual = pixel_at(&frame, sx, sy);
            for ch in 0..3 {
                assert!(
                    (i16::from(actual[ch]) - i16::from(expected[ch])).abs() <= 4,
                    "EXIF orientation {ori} corner {idx} channel {ch}: got {actual:?}, expected {expected:?}"
                );
            }
        }
    }
}

#[cfg(feature = "svg")]
#[test]
fn svg_viewport_clip_rounded_box_clip_and_embedded_text_render_cleanly() {
    let fonts = latin_fonts();
    // SVG with viewBox 40x40, blue rect overflowing to x=80 (outside viewBox), a <clipPath>
    // clipping a green overlay strictly to [22..36, 4..18], and hermetic text.
    let svg =
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 40 40">
      <defs>
        <clipPath id="badgeClip">
          <rect x="22" y="4" width="14" height="14"/>
        </clipPath>
      </defs>
      <rect x="0" y="0" width="80" height="40" fill="#2563eb"/>
      <rect x="0" y="0" width="40" height="40" fill="#16a34a" clip-path="url(#badgeClip)"/>
      <text x="4" y="32" font-family="Instrument Sans" font-size="14" fill="#ffffff">OK</text>
    </svg>"##;
    let mut images = ImageAssets::new();
    images.insert("logo", svg.as_slice());

    let spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 60.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "box",
                    "width": 40.0,
                    "height": 40.0,
                    "radius": 14.0,
                    "clip": true,
                    "child": {
                        "type": "image",
                        "key": "logo",
                        "fit": "fill"
                    }
                }
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let frame = session.render_frame(&page1(), None).unwrap();
    assert_all_opaque(&frame);

    // Outside SVG viewBox to the right (page x=60pt -> px 120) must remain pure white.
    assert_eq!(pixel_at(&frame, 120, 60), [255, 255, 255, 255]);
    // Rounded box corner at page (11pt, 11pt) -> px (22, 22) must be masked to pure white.
    assert_eq!(pixel_at(&frame, 21, 21), [255, 255, 255, 255]);
    // Inside the SVG blue rect outside <clipPath> (page 18pt, 18pt -> px 36, 36) must be blue.
    let inside = pixel_at(&frame, 36, 36);
    assert!(
        inside[2] > 200 && inside[0] < 80,
        "expected blue outside SVG clipPath, got {inside:?}"
    );
    // Inside <clipPath> [22..36, 4..18] -> page (38pt, 21pt) -> px (76, 42) must be green.
    let clipped_green = pixel_at(&frame, 76, 42);
    assert_eq!(
        clipped_green,
        [0x16, 0xa3, 0x4a, 255],
        "expected green inside SVG <clipPath>"
    );
    // Embedded white text inside the SVG should render bright pixels near y=22..34pt (px 44..68).
    let mut white_text_pixels = 0_usize;
    for y in 52..88 {
        for x in 28..88 {
            let px = pixel_at(&frame, x, y);
            if px[0] > 200 && px[1] > 200 && px[2] > 200 {
                white_text_pixels += 1;
            }
        }
    }
    assert!(
        white_text_pixels > 20,
        "expected hermetic SVG text ink inside blue rect, found only {white_text_pixels} bright pixels"
    );
}

#[cfg(feature = "svg")]
#[test]
fn svg_clip_path_cover_fit_without_box_clip_and_fractional_placement() {
    let fonts = latin_fonts();
    // 2:1 SVG (80x40) with:
    // - red rect extending past viewBox on all 4 sides (-40..120, -20..60),
    // - amber (0..20) & purple (60..80) side strips cropped by fit="cover" in a 1:1 slot,
    // - green center (20..60),
    // - blue rect clipped by <clipPath> strictly to [28..52, 8..32].
    let svg =
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40" viewBox="0 0 80 40">
      <defs>
        <clipPath id="innerClip">
          <rect x="28" y="8" width="24" height="24"/>
        </clipPath>
      </defs>
      <rect x="-40" y="-20" width="160" height="80" fill="#dc2626"/>
      <rect x="0" y="0" width="20" height="40" fill="#f59e0b"/>
      <rect x="60" y="0" width="20" height="40" fill="#9333ea"/>
      <rect x="20" y="0" width="40" height="40" fill="#16a34a"/>
      <rect x="0" y="0" width="80" height="40" fill="#2563eb" clip-path="url(#innerClip)"/>
    </svg>"##;
    let mut images = ImageAssets::new();
    images.insert("wide_svg", svg.as_slice());

    // Fractional padding (20.5pt) without box.clip places the 40x40 slot at [20.5..60.5, 20.5..60.5],
    // directly exercising `exact_integer_aligned == false` and `fit: "cover"` clipping in `paint_svg_image`.
    let spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 100.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "padding": { "top": 20.5, "right": 39.5, "bottom": 39.5, "left": 20.5 },
                "child": {
                    "type": "box",
                    "width": 40.0,
                    "height": 40.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": {
                        "type": "image",
                        "key": "wide_svg",
                        "fit": "cover"
                    }
                }
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let frame = session.render_frame(&page1(), None).unwrap();
    assert_all_opaque(&frame);

    // Zero ink anywhere outside [20..61, 20..61] (slot is [20.5..60.5, 20.5..60.5]):
    // proves both fit="cover" cropping of amber/purple sides and viewBox clipping of red overflow.
    for y in 0..100 {
        for x in 0..100 {
            if !(20..61).contains(&x) || !(20..61).contains(&y) {
                assert_eq!(
                    pixel_at(&frame, x, y),
                    [255, 255, 255, 255],
                    "SVG fit=cover/viewBox overflow leaked outside fractional slot at ({x}, {y})"
                );
            }
        }
    }

    // Center (40, 40) maps to SVG (40, 20), inside <clipPath> [28..52, 8..32] -> exact blue.
    assert_eq!(pixel_at(&frame, 40, 40), [0x25, 0x63, 0xeb, 255]);
    // (24, 24) and (56, 56) map to SVG (24, 4) and (56, 36), inside green band outside <clipPath> -> exact green.
    assert_eq!(pixel_at(&frame, 24, 24), [0x16, 0xa3, 0x4a, 255]);
    assert_eq!(pixel_at(&frame, 56, 56), [0x16, 0xa3, 0x4a, 255]);
}

#[test]
fn multi_script_variable_cjk_ttc_and_arabic_rtl_glyphs_render_and_cache() {
    let mut fonts = latin_fonts();

    // Register a 2-face synthetic CJK `.ttc` collection (face 0 Regular, face 1 Bold) and synthetic Arabic RTL font.
    let cjk_reg = build_synthetic_cjk_font();
    let cjk_bold = build_static_ttf(&StaticTtfSpec {
        base_bytes: &cjk_reg,
        rename: Some(("Test CJK", "Bold", "TestCJK-Bold")),
        os2_weight: Some(700),
    });
    let ttc = pack_ttc(&[&cjk_reg, &cjk_bold]);
    fonts.register(ttc).unwrap();

    let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[2].bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Test Arabic", "Regular", "TestArabic-Regular"),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[(0x0020, 3), (0x0627, 4), (0x0628, 5), (0x062A, 6)]),
    ));
    fonts.register(build_sfnt(version, tables)).unwrap();

    let images = ImageAssets::new();
    let mut themes = minimal_theme();
    themes["light"]["fonts"]["multi"] = json!(["Instrument Sans", "Test CJK", "Test Arabic"]);
    themes["light"]["textStyles"]["multi"] = json!({
        "fontRole": "multi",
        "size": 14.0,
        "weight": 400,
        "leading": 20.0,
        "color": "ink"
    });

    // Compare regular weight 400 vs bold weight 700 on variable `Instrument Sans`.
    let make_single_text = |style: &str, text: &str| {
        json!({
            "defaultPageSize": { "width": 220.0, "height": 50.0 },
            "themes": themes,
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                    "child": {
                        "type": "text",
                        "textStyle": style,
                        "runs": [{ "type": "text", "text": text }]
                    }
                }
            }]
        })
    };

    let reg_doc = compile(
        &make_single_text("body", "MMMMMM").to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let bold_doc = compile(
        &make_single_text("bold", "MMMMMM").to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut reg_sess = reg_doc.raster_session(&RasterOptions::default()).unwrap();
    let mut bold_sess = bold_doc.raster_session(&RasterOptions::default()).unwrap();
    let reg_frame = reg_sess.render_frame(&page1(), None).unwrap();
    let bold_frame = bold_sess.render_frame(&page1(), None).unwrap();
    let reg_ink = count_non_white_pixels(&reg_frame);
    let bold_ink = count_non_white_pixels(&bold_frame);
    assert!(reg_ink > 100);
    assert!(
        bold_ink > reg_ink,
        "variable font weight 700 ({bold_ink} ink px) must produce more ink than weight 400 ({reg_ink} ink px)"
    );

    // Multi-script Latin + CJK `.ttc` + Arabic RTL + Newsreader `opsz`.
    let multi_spec = json!({
        "defaultPageSize": { "width": 260.0, "height": 90.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 4.0,
                "children": [
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "serifDisplay",
                            "runs": [{ "type": "text", "text": "Optical 28pt" }]
                        }
                    },
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "multi",
                            "runs": [
                                { "type": "text", "text": "Latin \u{4E2D}\u{6587} " },
                                { "type": "strong", "runs": [{ "type": "text", "text": "\u{4E2D}\u{6587}" }] },
                                { "type": "text", "text": " \u{0627}\u{0628}\u{062A}" }
                            ]
                        }
                    }
                ]
            }
        }]
    });
    let multi_doc = compile(&multi_spec.to_string(), &fonts, &images).unwrap();
    assert!(
        multi_doc.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        multi_doc.diagnostics()
    );
    let mut sess = multi_doc.raster_session(&RasterOptions::default()).unwrap();
    let frame1 = sess.render_frame(&page1(), None).unwrap();
    let stats1 = sess.cache_stats();
    let frame2 = sess.render_frame(&page1(), None).unwrap();
    let stats2 = sess.cache_stats();

    assert_all_opaque(&frame1);
    assert!(count_non_white_pixels(&frame1) > 400);
    assert_eq!(frame1, frame2);
    assert!(
        stats1.0 >= 3,
        "expected >=3 cached glyph instances, got {stats1:?}"
    );
    assert!(
        stats1.1 >= 10,
        "expected >=10 cached glyph outlines, got {stats1:?}"
    );
    assert_eq!(
        stats1, stats2,
        "second frame must reuse all cached glyph instances and outlines"
    );
}

fn pt(v: f32) -> Pt {
    Pt::new("test", v).unwrap()
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

fn pixmap_px(pixmap: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let off = ((y * pixmap.width() + x) * 4) as usize;
    let d = pixmap.data();
    [d[off], d[off + 1], d[off + 2], d[off + 3]]
}

#[test]
fn glyph_outline_extraction_propagates_unhinted_draw_errors_and_allows_empty_glyphs() {
    // Build a valid static font whose `glyf` table is truncated so drawing a non-empty glyph
    // fails in both hinted and unhinted skrifa draw paths, while a valid empty/space glyph still returns Ok(None).
    let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[2].bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name");
    tables.push((
        *b"name",
        build_utf16_name_table("Corrupt Glyf", "Regular", "CorruptGlyf-Regular"),
    ));

    // Locate a 3+ contour simple glyph (e.g. 'B') in the unmodified font before mutating its contour order.
    let clean_bytes = build_sfnt(version, tables.clone());
    let (space_gid, letter_b_gid, glyph_start, glyph_end) = {
        let clean_ref = skrifa::FontRef::from_index(&clean_bytes, 0).unwrap();
        let charmap = skrifa::MetadataProvider::charmap(&clean_ref);
        let space_gid = charmap.map(' ').unwrap().to_u32();
        let letter_b_gid = charmap.map('B').unwrap().to_u32();
        let loca = skrifa::raw::TableProvider::loca(&clean_ref, None).unwrap();
        let glyph_start = loca
            .get_raw(letter_b_gid as usize)
            .expect("loca offset for 'B'") as usize;
        let glyph_end = loca
            .get_raw((letter_b_gid as usize) + 1)
            .expect("loca next offset for 'B'") as usize;
        (space_gid, letter_b_gid, glyph_start, glyph_end)
    };
    assert!(glyph_end > glyph_start + 16);

    // Verify space glyph extracts cleanly as Ok(None) and 'B' as Ok(Some(Path)) on the valid font.
    let mut clean_fonts = FontSet::new();
    let clean_faces = clean_fonts.register(clean_bytes).unwrap();
    let clean_blob = clean_faces[0].blob_id;
    let mut clean_cache = GlyphOutlineCache::new();
    let clean_inst = clean_cache
        .resolve_instance_for_test(&clean_fonts, clean_blob, 0, 24.0, &[])
        .unwrap();
    assert!(
        clean_cache
            .get_or_build_outline_for_test(&clean_fonts, clean_inst, space_gid)
            .unwrap()
            .is_none(),
        "valid empty space glyph must return Ok(None)"
    );
    assert!(
        clean_cache
            .get_or_build_outline_for_test(&clean_fonts, clean_inst, letter_b_gid)
            .unwrap()
            .is_some(),
        "valid letter glyph must return Ok(Some(Path))"
    );

    // Swap `endPtsOfContours[0]` and `endPtsOfContours[1]` on 'B' (which has 3 contours, keeping
    // the final contour end point intact so `outlines.get(gid)` succeeds while both hinted and
    // unhinted `glyph.draw(...)` fail with `DrawError::Malformed`).

    for (tag, data) in &mut tables {
        if tag == b"glyf" {
            let num_contours = i16::from_be_bytes([data[glyph_start], data[glyph_start + 1]]);
            assert!(
                num_contours >= 3,
                "expected 'B' to be a >=3-contour simple glyph, got {num_contours}"
            );
            let e0 = [data[glyph_start + 10], data[glyph_start + 11]];
            let e1 = [data[glyph_start + 12], data[glyph_start + 13]];
            data[glyph_start + 10] = e1[0];
            data[glyph_start + 11] = e1[1];
            data[glyph_start + 12] = e0[0];
            data[glyph_start + 13] = e0[1];
        }
    }
    let corrupt_bytes = build_sfnt(version, tables);
    let mut corrupt_fonts = FontSet::new();
    let corrupt_faces = corrupt_fonts.register(corrupt_bytes).unwrap();
    let corrupt_blob = corrupt_faces[0].blob_id;
    let mut corrupt_cache = GlyphOutlineCache::new();
    let corrupt_inst = corrupt_cache
        .resolve_instance_for_test(&corrupt_fonts, corrupt_blob, 0, 24.0, &[])
        .unwrap();
    let err = corrupt_cache
        .get_or_build_outline_for_test(&corrupt_fonts, corrupt_inst, letter_b_gid)
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::RasterEmitFailed);
    let msg = err.to_string();
    assert!(
        msg.contains(&format!("failed to extract glyph {letter_b_gid} outline")),
        "expected structured glyph extraction error message, got: {msg}"
    );
}

#[test]
fn mask_pool_release_evicts_oldest_mask_when_full() {
    let mut pool = MaskPool::new();
    for size in 10..18_u32 {
        pool.release(Mask::new(size, size).unwrap());
    }
    assert_eq!(pool.pooled_sizes().len(), 8);
    assert_eq!(pool.pooled_sizes()[0], (10, 10));

    // Releasing a 9th mask must evict the oldest (10x10) and retain the new (99x99) mask.
    pool.release(Mask::new(99, 99).unwrap());
    let sizes = pool.pooled_sizes();
    assert_eq!(sizes.len(), 8);
    assert!(
        !sizes.contains(&(10, 10)),
        "oldest mask (10x10) must be evicted when pool is full: {sizes:?}"
    );
    assert_eq!(sizes[0], (11, 11));
    assert_eq!(sizes[7], (99, 99));

    // Acquiring (99, 99) reuses the pooled mask instead of allocating fresh.
    let reused = pool.acquire(99, 99).unwrap();
    assert_eq!((reused.width(), reused.height()), (99, 99));
    assert_eq!(pool.pooled_sizes().len(), 7);
}

#[test]
fn paint_box_stroke_degenerate_uniform_stroke_fills_rounded_outer_rect() {
    let mut pixmap = Pixmap::new(80, 40).unwrap();
    pixmap.fill(Color::WHITE);
    let mut mask_pool = MaskPool::new();
    let mut target = RenderTarget::new(&mut pixmap, &mut mask_pool, 1.0, 0.0, 0.0);

    // Case 1: exact boundary `weight == min(w, h)` (`12.0 == min(24.0, 12.0)`), dashed style.
    // Degenerate path fills the entire rounded outer rect solidly (ignoring dash pattern).
    let stroke_eq = BoundBoxStroke::Uniform(BoundStrokeSide {
        weight: pt(12.0),
        color: rgba(0x25, 0x63, 0xeb, 255),
        style: StrokeStyle::Dashed,
    });
    paint_box_stroke(&mut target, 10.0, 10.0, 24.0, 12.0, 4.0, &stroke_eq).unwrap();

    // Case 2: strictly exceeding `weight > min(w, h)` (`24.0 > min(16.0, 16.0)`), dotted style.
    let stroke_gt = BoundBoxStroke::Uniform(BoundStrokeSide {
        weight: pt(24.0),
        color: rgba(0xdc, 0x26, 0x26, 255),
        style: StrokeStyle::Dotted,
    });
    paint_box_stroke(&mut target, 44.0, 10.0, 16.0, 16.0, 5.0, &stroke_gt).unwrap();
    target.finish();

    // Case 1 assertions: solid blue interior across full center, rounded corner & outside stay white.
    assert_eq!(pixmap_px(&pixmap, 22, 16), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(pixmap_px(&pixmap, 15, 16), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(pixmap_px(&pixmap, 29, 16), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(pixmap_px(&pixmap, 10, 10), [255, 255, 255, 255]);
    assert_eq!(pixmap_px(&pixmap, 8, 16), [255, 255, 255, 255]);
    assert_eq!(pixmap_px(&pixmap, 36, 16), [255, 255, 255, 255]);

    // Case 2 assertions: solid red interior, rounded corner & outside stay white.
    assert_eq!(pixmap_px(&pixmap, 52, 18), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(pixmap_px(&pixmap, 44, 10), [255, 255, 255, 255]);
    assert_eq!(pixmap_px(&pixmap, 42, 18), [255, 255, 255, 255]);
    assert_eq!(pixmap_px(&pixmap, 62, 18), [255, 255, 255, 255]);
}

#[test]
fn paint_paragraph_underlined_link_clips_strictly_to_matching_link_spans() {
    let fonts = latin_fonts();
    let blob_id = fonts.faces()[0].blob_id;
    let face_index = fonts.faces()[0].face_index;
    let font_ref =
        skrifa::FontRef::from_index(fonts.blob_bytes(blob_id).unwrap(), face_index).unwrap();
    let space_gid = skrifa::MetadataProvider::charmap(&font_ref)
        .map(' ')
        .unwrap()
        .to_u32();

    // Glyph run spans x = 10..110pt (advance = 100pt) with link_index = Some(0),
    // while line.link_spans has matching link_index 0 ONLY on [30..70] and a foreign link_index 1 on [80..100].
    let paragraph = ShapedParagraph {
        text: " ".to_owned(),
        width: pt(100.0),
        height: pt(30.0),
        is_rtl: false,
        top_half_leading: Pt::ZERO,
        missing_glyphs: Vec::new(),
        lines: vec![ShapedLine {
            top: Pt::ZERO,
            height: pt(30.0),
            baseline: pt(20.0),
            offset_x: Pt::ZERO,
            advance: pt(100.0),
            visible_advance: pt(100.0),
            text_range: 0..1,
            glyph_runs: vec![ShapedGlyphRun {
                run_index: 0,
                blob_id,
                face_index,
                font_size: pt(14.0),
                is_rtl: false,
                x: pt(10.0),
                baseline_y: pt(20.0),
                ascent: pt(11.0),
                descent: pt(3.0),
                advance: pt(100.0),
                underline_offset: pt(6.0),
                underline_thickness: pt(2.0),
                variations: Vec::new(),
                glyphs: vec![ShapedGlyph {
                    id: space_gid,
                    x_offset: Pt::ZERO,
                    y_offset: Pt::ZERO,
                    x_advance: pt(100.0),
                    text_range: 0..1,
                }],
            }],
            link_spans: vec![
                ShapedLinkSpan {
                    link_index: 0,
                    rect: Rect::new(pt(30.0), pt(8.0), pt(40.0), pt(16.0)).unwrap(),
                },
                ShapedLinkSpan {
                    link_index: 1,
                    rect: Rect::new(pt(80.0), pt(8.0), pt(20.0), pt(16.0)).unwrap(),
                },
            ],
        }],
    };

    let mut pixmap = Pixmap::new(130, 40).unwrap();
    pixmap.fill(Color::WHITE);
    let mut mask_pool = MaskPool::new();
    let mut glyph_cache = GlyphOutlineCache::new();
    let mut target = RenderTarget::new(&mut pixmap, &mut mask_pool, 1.0, 0.0, 0.0);

    paint_paragraph(
        &mut target,
        &fonts,
        &mut glyph_cache,
        &paragraph,
        0.0,
        0.0,
        |_| {
            Ok((
                BoundRunStyle {
                    font_stack: FontStackId::new(0),
                    size: pt(14.0),
                    weight: 400,
                    italic: false,
                    letter_spacing: Pt::ZERO,
                    color: rgba(0xdc, 0x26, 0x26, 255),
                    tnum: false,
                    underline: true,
                    superscript: false,
                },
                Some(0),
            ))
        },
    )
    .unwrap();
    target.finish();

    // Underline sits at y = 20 + 6 = 26 (thickness 2 -> y = 25..27) ONLY on x in [30..70].
    for x in 31..69 {
        assert_eq!(
            pixmap_px(&pixmap, x, 26),
            [0xdc, 0x26, 0x26, 255],
            "expected red underline inside matching link_span at x={x}"
        );
    }
    // No underline bleed left of link_span (x = 10..29) or right of link_span (x = 71..120, including link_index=1 at 80..100).
    for y in 24..29 {
        for x in (0..29).chain(71..130) {
            assert_eq!(
                pixmap_px(&pixmap, x, y),
                [255, 255, 255, 255],
                "underline bled outside matching link_span at ({x}, {y})"
            );
        }
    }
}

#[test]
fn paint_chart_scene_zero_area_clip_rect_keeps_text_cursor_aligned() {
    let fonts = latin_fonts();
    let make_text = |content: &str, x: f32, y: f32, color: Rgba| {
        ChartPrimitive::Text(ChartText {
            content: content.to_owned(),
            position: Point { x: pt(x), y: pt(y) },
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::Alphabetic,
            size: pt(18.0),
            weight: 600,
            italic: false,
            tnum: false,
            color,
            numeric: None,
        })
    };

    let red = rgba(0xdc, 0x26, 0x26, 255);
    let blue = rgba(0x25, 0x63, 0xeb, 255);
    let viewport = ChartViewport::new(pt(160.0), pt(110.0)).unwrap();
    let plot_box = Rect::new(Pt::ZERO, Pt::ZERO, pt(160.0), pt(110.0)).unwrap();

    let make_scene = |primitives: Vec<ChartPrimitive>| ChartScene {
        viewport,
        plot_box,
        font_families: vec!["Instrument Sans".to_owned()],
        primitives,
        zero_baseline: None,
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        domains: None,
        category_ticks: None,
        legend: None,
        value_labels: None,
        segment_labels: None,
        end_labels: None,
        stacked_area: None,
        polar: None,
        sankey: None,
        treemap: None,
    };

    let scene_with_zero_clips = make_scene(vec![
        // Zero-width ClipRect containing direct Text + Tagged-nested Text (2 Text leaves).
        ChartPrimitive::ClipRect {
            rect: Rect::new(pt(10.0), pt(10.0), Pt::ZERO, pt(40.0)).unwrap(),
            children: vec![
                make_text("SKIP_A", 10.0, 22.0, red),
                ChartPrimitive::Tagged {
                    tag: ChartTag::Chrome(ChartChromeKind::Axis),
                    children: vec![make_text("SKIP_B", 10.0, 38.0, red)],
                },
            ],
        },
        // Zero-height ClipRect containing 1 Text leaf.
        ChartPrimitive::ClipRect {
            rect: Rect::new(pt(10.0), pt(48.0), pt(100.0), Pt::ZERO).unwrap(),
            children: vec![make_text("SKIP_C", 10.0, 52.0, red)],
        },
        // Visible Text leaf after both zero-area ClipRects (pre_shaped index 3).
        make_text("AFTER", 20.0, 86.0, blue),
    ]);
    let reference_scene = make_scene(vec![make_text("AFTER", 20.0, 86.0, blue)]);

    let render_scene = |scene: &ChartScene| -> Pixmap {
        let mut pixmap = Pixmap::new(160, 110).unwrap();
        pixmap.fill(Color::WHITE);
        let mut mask_pool = MaskPool::new();
        let mut glyph_cache = GlyphOutlineCache::new();
        let mut chart_texts = IndexMap::new();
        let mut dashed_paths = DashedPathCache::new();
        let mut target = RenderTarget::new(&mut pixmap, &mut mask_pool, 1.0, 0.0, 0.0);
        let mut ctx = ChartRasterContext {
            fonts: &fonts,
            glyph_cache: &mut glyph_cache,
            chart_texts: &mut chart_texts,
            dashed_paths: &mut dashed_paths,
            overrides: None,
        };
        paint_chart_scene(&mut target, &mut ctx, NodeId::new(0), 0.0, 0.0, scene).unwrap();
        target.finish();
        pixmap
    };

    let actual = render_scene(&scene_with_zero_clips);
    let expected = render_scene(&reference_scene);
    assert_eq!(
        actual.data(),
        expected.data(),
        "zero-area ClipRect must keep text_cursor aligned so subsequent Text renders identically to reference"
    );

    // Sanity-check that actual rendered zero red pixels, zero blue pixels above y=55, and real blue ink near y=65..95.
    let mut blue_top = 0_usize;
    let mut blue_bottom = 0_usize;
    for y in 0..110 {
        for x in 0..160 {
            let p = pixmap_px(&actual, x, y);
            assert!(
                !(p[0] > 180 && p[1] < 80 && p[2] < 80),
                "skipped zero-area ClipRect text leaked red ink at ({x}, {y}): {p:?}"
            );
            if p[2] > 180 && p[0] < 120 {
                if y < 55 {
                    blue_top += 1;
                } else {
                    blue_bottom += 1;
                }
            }
        }
    }
    assert_eq!(blue_top, 0);
    assert!(
        blue_bottom > 50,
        "expected visible blue AFTER glyphs below y=55, got {blue_bottom}"
    );
}

#[test]
fn stroke_reveal_supports_bezier_curves_rounded_rect_open_truncation_zero_dash_drift_and_miter_guard()
 {
    // 1. Quadratic and cubic Bézier curves integrate exact geometric arc length (<= 1e-3 pt).
    let mut quad_pb = PathBuilder::new();
    quad_pb.move_to(0.0, 0.0);
    quad_pb.quad_to(50.0, 100.0, 100.0, 0.0);
    let quad_path = quad_pb.finish().unwrap();
    let parsed_quad = parse_path(&quad_path);
    assert_eq!(parsed_quad.subpaths.len(), 1);
    // Exact arc length of y = 2x - 0.02x^2 on [0, 100]: 50 * (sqrt(5) + 0.5 * asinh(2)) ≈ 147.89428575pt.
    assert!(
        (parsed_quad.total_len - 147.894_285_75).abs() < 1e-3,
        "unexpected quad arc length: {}",
        parsed_quad.total_len
    );

    let r = 20.0_f32;
    let rounded = rounded_rect_path(10.0, 10.0, 120.0, 80.0, r).unwrap();
    let parsed_rr = parse_path(&rounded);
    assert_eq!(parsed_rr.subpaths.len(), 1);
    assert!(parsed_rr.subpaths[0].closed);
    // Exact perimeter of 120x80 rounded rect with r=20: 2*(80 + 40) + 2*pi*20 ≈ 365.6637pt (KAPPA circle approx within 0.05pt).
    let expected_perim = 2.0 * (80.0 + 40.0) + 2.0 * std::f64::consts::PI * f64::from(r);
    assert!(
        (parsed_rr.total_len - expected_perim).abs() < 0.05,
        "unexpected rounded_rect perimeter: {} vs {}",
        parsed_rr.total_len,
        expected_perim
    );

    // Monotonic progressive ink growth across a curved rounded_rect_path (`radius > 0`),
    // plus curved dashed `0 px` drift and cache hit reuse.
    let render_curved =
        |style: StrokeStyle, progress: f32, cache: &mut DashedPathCache| -> Pixmap {
            let mut pm = Pixmap::new(150, 110).unwrap();
            pm.fill(Color::WHITE);
            let mut pool = MaskPool::new();
            let mut target = RenderTarget::new(&mut pm, &mut pool, 1.0, 0.0, 0.0);
            let side = BoundStrokeSide {
                weight: pt(3.0),
                color: rgba(0x25, 0x63, 0xeb, 255),
                style,
            };
            stroke_path_with_reveal(
                &mut target,
                cache,
                &rounded,
                side,
                StrokeReveal {
                    progress,
                    fill_mode: None,
                    order: None,
                },
            )
            .unwrap();
            target.finish();
            pm
        };
    let count_ink = |pm: &Pixmap| -> usize {
        pm.data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p != [255, 255, 255, 255])
            .count()
    };

    let mut rr_cache = DashedPathCache::new();
    let rr_0 = render_curved(StrokeStyle::Solid, 0.0, &mut rr_cache);
    let rr_25 = render_curved(StrokeStyle::Solid, 0.25, &mut rr_cache);
    let rr_50 = render_curved(StrokeStyle::Solid, 0.50, &mut rr_cache);
    let rr_100 = render_curved(StrokeStyle::Solid, 1.00, &mut rr_cache);
    assert_eq!(count_ink(&rr_0), 0);
    assert!(count_ink(&rr_25) > 50);
    assert!(count_ink(&rr_50) > count_ink(&rr_25));
    assert!(count_ink(&rr_100) > count_ink(&rr_50));
    let bl_25: usize = (60..105)
        .flat_map(|y| (5..60).map(move |x| (x, y)))
        .filter(|&(x, y)| pixmap_px(&rr_25, x, y) != [255, 255, 255, 255])
        .count();
    assert_eq!(
        bl_25, 0,
        "p=0.25 rounded rect must not yet reach bottom-left corner"
    );

    // Dashed rounded rect: 0 px dash drift on top edge prefix between p=0.50, p=0.75, and p=1.00.
    let rr_dash_50 = render_curved(StrokeStyle::Dashed, 0.50, &mut rr_cache);
    let rr_dash_75 = render_curved(StrokeStyle::Dashed, 0.75, &mut rr_cache);
    let rr_dash_100 = render_curved(StrokeStyle::Dashed, 1.00, &mut rr_cache);
    assert!(rr_cache.len() >= 1 && rr_cache.hit_count() >= 1);
    for y in 0..22 {
        for x in 32..105 {
            assert_eq!(
                pixmap_px(&rr_dash_50, x, y),
                pixmap_px(&rr_dash_100, x, y),
                "dashed rounded rect drifted at p=0.50 vs resting at ({x}, {y})"
            );
            assert_eq!(
                pixmap_px(&rr_dash_75, x, y),
                pixmap_px(&rr_dash_100, x, y),
                "dashed rounded rect drifted at p=0.75 vs resting at ({x}, {y})"
            );
        }
    }

    // 2. Closed triangle truncated early at `p = 0.5` must stay OPEN (zero `PathSegment::Close`).
    let mut cache = DashedPathCache::new();
    let mut tri_pb = PathBuilder::new();
    tri_pb.move_to(10.0, 10.0);
    tri_pb.line_to(90.0, 10.0);
    tri_pb.line_to(50.0, 70.0);
    tri_pb.close();
    let tri_path = tri_pb.finish().unwrap();
    let parsed_tri = parse_path(&tri_path);
    assert_eq!(parsed_tri.subpaths.len(), 1);
    assert!(parsed_tri.subpaths[0].closed);

    let mut half_tri_pb = PathBuilder::new();
    append_revealed_subpath(
        &parsed_tri.subpaths[0],
        parsed_tri.total_len * 0.5,
        None,
        &Transform::identity(),
        &mut cache,
        &mut half_tri_pb,
    );
    let half_tri_path = half_tri_pb.finish().unwrap();
    assert!(
        !half_tri_path
            .segments()
            .any(|seg| matches!(seg, PathSegment::Close)),
        "partially truncated closed subpath must never emit premature PathSegment::Close"
    );

    // 3. Dashed polyline rendered at `p = 0.50`, `0.75`, `1.00`: `0 px` drift behind advancing tip
    //    and cache hit reuse on repeated renders.
    let mut poly_pb = PathBuilder::new();
    poly_pb.move_to(10.0, 20.0);
    poly_pb.line_to(60.0, 70.0);
    poly_pb.line_to(110.0, 20.0);
    let poly_path = poly_pb.finish().unwrap();

    let render_poly = |progress: f32, dashed_cache: &mut DashedPathCache| -> Pixmap {
        let mut pm = Pixmap::new(130, 100).unwrap();
        pm.fill(Color::WHITE);
        let mut pool = MaskPool::new();
        let mut target = RenderTarget::new(&mut pm, &mut pool, 1.0, 0.0, 0.0);
        let side = BoundStrokeSide {
            weight: pt(3.0),
            color: rgba(0x25, 0x63, 0xeb, 255),
            style: StrokeStyle::Dashed,
        };
        stroke_path_with_reveal(
            &mut target,
            dashed_cache,
            &poly_path,
            side,
            StrokeReveal {
                progress,
                fill_mode: None,
                order: None,
            },
        )
        .unwrap();
        target.finish();
        pm
    };

    let mut dash_cache = DashedPathCache::new();
    let pm_00 = render_poly(0.0, &mut dash_cache);
    let pm_50 = render_poly(0.50, &mut dash_cache);
    let pm_75 = render_poly(0.75, &mut dash_cache);
    let pm_100 = render_poly(1.00, &mut dash_cache);
    assert!(
        dash_cache.len() >= 1 && dash_cache.hit_count() >= 1,
        "expected DashedPathCache hit across repeated polyline renders, got len={} hits={}",
        dash_cache.len(),
        dash_cache.hit_count()
    );
    // `p = 0.0` draws zero ink.
    assert!(
        pm_00
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [255, 255, 255, 255])
    );
    // Every pixel strictly inside the left prefix (`x in 0..46`, well behind the `p = 0.50` tip)
    // must match `p = 1.00` bit-for-bit across `p = 0.50` and `p = 0.75` (`0 px` dash drift!).
    let mut prefix_ink_px = 0_usize;
    for y in 0..100 {
        for x in 0..46 {
            let p50 = pixmap_px(&pm_50, x, y);
            let p75 = pixmap_px(&pm_75, x, y);
            let p100 = pixmap_px(&pm_100, x, y);
            assert_eq!(
                p50, p100,
                "dashed polyline drifted at p=0.50 vs resting at ({x}, {y}): {p50:?} vs {p100:?}"
            );
            assert_eq!(
                p75, p100,
                "dashed polyline drifted at p=0.75 vs resting at ({x}, {y}): {p75:?} vs {p100:?}"
            );
            if p100 != [255, 255, 255, 255] {
                prefix_ink_px += 1;
            }
        }
    }
    assert!(
        prefix_ink_px > 40,
        "expected non-trivial dashed polyline ink in prefix, got {prefix_ink_px}"
    );
    // Right half (`x >= 80`) must remain completely blank at `p = 0.50` and have ink at `p = 1.00`.
    let mut right_50 = 0_usize;
    let mut right_100 = 0_usize;
    for y in 0..100 {
        for x in 80..130 {
            if pixmap_px(&pm_50, x, y) != [255, 255, 255, 255] {
                right_50 += 1;
            }
            if pixmap_px(&pm_100, x, y) != [255, 255, 255, 255] {
                right_100 += 1;
            }
        }
    }
    assert_eq!(right_50, 0, "p=0.50 must not draw unrevealed tail");
    assert!(right_100 > 40, "p=1.00 must draw tail");

    // 4. 90-degree corner polyline truncated right at the corner (`p = 0.5` and `p = 0.5 + 1e-7`)
    //    must suppress tiny stubs and emit ZERO rogue miter spike past `x = 74`.
    let mut corner_pb = PathBuilder::new();
    corner_pb.move_to(20.0, 20.0);
    corner_pb.line_to(70.0, 20.0);
    corner_pb.line_to(70.0, 70.0);
    let corner_path = corner_pb.finish().unwrap();
    for p in [0.5_f32, 0.5 + 1e-7] {
        let mut pm = Pixmap::new(100, 100).unwrap();
        pm.fill(Color::WHITE);
        let mut pool = MaskPool::new();
        let mut target = RenderTarget::new(&mut pm, &mut pool, 1.0, 0.0, 0.0);
        let side = BoundStrokeSide {
            weight: pt(4.0),
            color: rgba(0x11, 0x18, 0x27, 255),
            style: StrokeStyle::Solid,
        };
        stroke_path_with_reveal(
            &mut target,
            &mut dash_cache,
            &corner_path,
            side,
            StrokeReveal {
                progress: p,
                fill_mode: None,
                order: None,
            },
        )
        .unwrap();
        target.finish();
        for y in 0..100 {
            for x in 74..100 {
                assert_eq!(
                    pixmap_px(&pm, x, y),
                    [255, 255, 255, 255],
                    "rogue miter spike bled past corner at p={p} ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn resolve_emphasis_fill_blend_uses_wcag_luminance_for_auto() {
    use tiny_skia::BlendMode;

    assert_eq!(
        resolve_emphasis_fill_blend(EmphasisFillBlend::Auto, None),
        BlendMode::Multiply
    );
    let light_paper = BoundFill::Solid(rgba(0xfb, 0xf9, 0xf5, 255));
    assert_eq!(
        resolve_emphasis_fill_blend(EmphasisFillBlend::Auto, Some(&light_paper)),
        BlendMode::Multiply
    );
    let dark_page = BoundFill::Solid(rgba(0x0f, 0x17, 0x2a, 255));
    assert_eq!(
        resolve_emphasis_fill_blend(EmphasisFillBlend::Auto, Some(&dark_page)),
        BlendMode::Screen
    );
    let faint_tint = BoundFill::Solid(rgba(0x0f, 0x17, 0x2a, 32));
    assert_eq!(
        resolve_emphasis_fill_blend(EmphasisFillBlend::Auto, Some(&faint_tint)),
        BlendMode::Multiply
    );
    let dark_grad = BoundFill::LinearGradient {
        start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
        end: ValidatedGradientPoint { x: 1.0, y: 1.0 },
        stops: vec![
            BoundGradientStop {
                offset: 0.0,
                color: rgba(0x0f, 0x17, 0x2a, 255),
            },
            BoundGradientStop {
                offset: 1.0,
                color: rgba(0x1e, 0x29, 0x3b, 255),
            },
        ],
    };
    assert_eq!(
        resolve_emphasis_fill_blend(EmphasisFillBlend::Auto, Some(&dark_grad)),
        BlendMode::Screen
    );
    assert_eq!(
        resolve_emphasis_fill_blend(EmphasisFillBlend::Multiply, Some(&dark_page)),
        BlendMode::Multiply
    );
    assert_eq!(
        resolve_emphasis_fill_blend(EmphasisFillBlend::Screen, Some(&light_paper)),
        BlendMode::Screen
    );
    assert_eq!(
        resolve_emphasis_fill_blend(EmphasisFillBlend::SourceOver, Some(&light_paper)),
        BlendMode::SourceOver
    );
}

#[test]
fn table_rows_share_split_transform_normalizes_identity_and_compares_resolved_matrices() {
    let row0_bbox = [10.0, 40.0, 310.0, 66.0];
    let row1_bbox = [10.0, 66.0, 310.0, 92.0];
    let mk_ov = |transform: Option<Transform2D>| ValidatedTargetOverride {
        opacity: None,
        transform,
        wipe: None,
        stroke_reveal: None,
    };

    // 1. Explicit identity Transform2D on row 0 matches untargeted row 1.
    let mut ov = ValidatedTableOverrides::default();
    ov.row_overrides
        .insert(0, mk_ov(Some(Transform2D::default())));
    assert!(
        table_rows_share_split_transform(&ov, 0, row0_bbox, 1, row1_bbox),
        "explicit identity transform on row 0 must equal untargeted row 1"
    );

    // 2. Identical non-identity Center-pivoted scale on distinct rows has DIFFERENT resolved matrices.
    let mut center_scale = ValidatedTableOverrides::default();
    let tr_center_scale = Transform2D {
        scale_y: 1.5,
        anchor: TransformAnchor::Center {},
        ..Default::default()
    };
    center_scale
        .row_overrides
        .insert(0, mk_ov(Some(tr_center_scale)));
    center_scale
        .row_overrides
        .insert(1, mk_ov(Some(tr_center_scale)));
    assert!(
        !table_rows_share_split_transform(&center_scale, 0, row0_bbox, 1, row1_bbox),
        "rows with different Center pivots must NOT be treated as sharing a split transform"
    );

    // 3. Identical pure translation resolves to identical page-space matrices across rows.
    let mut pure_translate = ValidatedTableOverrides::default();
    let tr_translate = Transform2D {
        translate_x: 12.0,
        translate_y: -4.0,
        ..Default::default()
    };
    pure_translate
        .row_overrides
        .insert(0, mk_ov(Some(tr_translate)));
    pure_translate
        .row_overrides
        .insert(1, mk_ov(Some(tr_translate)));
    assert!(
        table_rows_share_split_transform(&pure_translate, 0, row0_bbox, 1, row1_bbox),
        "identical pure translation resolves to identical page-space matrix"
    );
}

#[test]
fn scenario_3_generalized_dash_zero_drift_multi_interval_offset_closed_and_dotted() {
    use tiny_skia::{LineCap, LineJoin, Paint, Stroke, StrokeDash};

    let page_ts = Transform::from_scale(2.0, 2.0);
    let mut cache = DashedPathCache::new();
    let mut black = Paint::default();
    black.set_color_rgba8(0, 0, 0, 255);
    black.anti_alias = true;

    let render_resting = |path: &tiny_skia::Path,
                          dash_array: &[f32],
                          dash_offset: f32,
                          line_cap: LineCap|
     -> Pixmap {
        let mut pm = Pixmap::new(400, 200).unwrap();
        let stroke = Stroke {
            width: 3.0,
            line_cap,
            line_join: LineJoin::Round,
            dash: StrokeDash::new(dash_array.to_vec(), dash_offset),
            ..Stroke::default()
        };
        pm.stroke_path(path, &black, &stroke, page_ts, None);
        pm
    };

    let render_revealed = |path: &tiny_skia::Path,
                           dash_array: &[f32],
                           dash_offset: f32,
                           line_cap: LineCap,
                           progress: f64,
                           cache: &mut DashedPathCache|
     -> Pixmap {
        let parsed = parse_path(path);
        let mut pb = PathBuilder::new();
        let mut rem = parsed.total_len * progress;
        for sp in &parsed.subpaths {
            if rem <= 1e-6 {
                break;
            }
            let sp_budget = rem.min(sp.total_len);
            append_revealed_subpath(
                sp,
                sp_budget,
                Some((dash_array, dash_offset)),
                &page_ts,
                cache,
                &mut pb,
            );
            rem = (rem - sp.total_len).max(0.0);
        }
        let mut pm = Pixmap::new(400, 200).unwrap();
        if let Some(partial) = pb.finish() {
            let stroke = Stroke {
                width: 3.0,
                line_cap,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            pm.stroke_path(&partial, &black, &stroke, page_ts, None);
        }
        pm
    };

    let count_ink = |pm: &Pixmap| -> usize {
        pm.data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 0)
            .count()
    };

    // Assert zero phase drift: every opaque/painted pixel in `partial` lands strictly within
    // resting dashed ink (zero out-of-phase pixels) except possibly the newly created cut cap.
    let assert_zero_phase_drift = |label: &str, resting: &Pixmap, partial: &Pixmap| {
        let rest_ink = count_ink(resting);
        let part_ink = count_ink(partial);
        assert!(
            part_ink > 0 && part_ink <= rest_ink + 20,
            "{label}: unexpected ink count partial={part_ink} resting={rest_ink}"
        );
        let mut out_of_phase = 0usize;
        for (r, p) in resting
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(partial.data().as_chunks::<4>().0.iter())
        {
            if p[3] > 16 && r[3] == 0 {
                out_of_phase += 1;
            }
        }
        assert_eq!(
            out_of_phase, 0,
            "{label}: detected {out_of_phase} out-of-phase pixels relative to resting Path::dash"
        );
    };

    // Case A: 2-element straight line `dasharray="4 3"`, `dashoffset=0`.
    let mut pb = PathBuilder::new();
    pb.move_to(10.0, 20.0);
    pb.line_to(190.0, 20.0);
    let line = pb.finish().unwrap();
    let rest_line = render_resting(&line, &[4.0, 3.0], 0.0, LineCap::Butt);
    let rev_line_mid = render_revealed(&line, &[4.0, 3.0], 0.0, LineCap::Butt, 0.5, &mut cache);
    let rev_line_end = render_revealed(&line, &[4.0, 3.0], 0.0, LineCap::Butt, 0.999, &mut cache);
    assert_zero_phase_drift("2-element line mid", &rest_line, &rev_line_mid);
    assert_zero_phase_drift("2-element line 0.999", &rest_line, &rev_line_end);
    assert!(count_ink(&rev_line_mid) < count_ink(&rev_line_end));

    // Case B: 4-element curved cubic Bézier `dasharray="4 2 1 2"`, `dashoffset=1.5`.
    let mut pb = PathBuilder::new();
    pb.move_to(10.0, 50.0);
    pb.cubic_to(70.0, 20.0, 130.0, 80.0, 190.0, 50.0);
    let cubic = pb.finish().unwrap();
    let rest_cubic = render_resting(&cubic, &[4.0, 2.0, 1.0, 2.0], 1.5, LineCap::Butt);
    let rev_cubic_mid = render_revealed(
        &cubic,
        &[4.0, 2.0, 1.0, 2.0],
        1.5,
        LineCap::Butt,
        0.45,
        &mut cache,
    );
    let rev_cubic_end = render_revealed(
        &cubic,
        &[4.0, 2.0, 1.0, 2.0],
        1.5,
        LineCap::Butt,
        0.999,
        &mut cache,
    );
    assert_zero_phase_drift("4-element cubic mid", &rest_cubic, &rev_cubic_mid);
    assert_zero_phase_drift("4-element cubic 0.999", &rest_cubic, &rev_cubic_end);

    // Case C: Closed circle with negative dashoffset (`first_index % 2 == 1` at -3.5, and
    // `first_index % 2 == 0` at -8.0 -> adj_offset = 2.0).
    let circle = PathBuilder::from_circle(100.0, 50.0, 32.0).unwrap();
    for offset in [-3.5_f32, -8.0_f32] {
        let rest_c = render_resting(&circle, &[6.0, 4.0], offset, LineCap::Butt);
        let rev_c_mid =
            render_revealed(&circle, &[6.0, 4.0], offset, LineCap::Butt, 0.4, &mut cache);
        let rev_c_end = render_revealed(
            &circle,
            &[6.0, 4.0],
            offset,
            LineCap::Butt,
            0.999,
            &mut cache,
        );
        assert_zero_phase_drift(
            &format!("closed circle offset={offset} mid"),
            &rest_c,
            &rev_c_mid,
        );
        assert_zero_phase_drift(
            &format!("closed circle offset={offset} 0.999"),
            &rest_c,
            &rev_c_end,
        );
        assert!(count_ink(&rev_c_mid) < count_ink(&rev_c_end));
    }

    // Case D: Dotted stroke `dasharray="0 6"` with `LineCap::Round`.
    let rest_dots = render_resting(&line, &[0.0, 6.0], 0.0, LineCap::Round);
    let rev_dots_30 = render_revealed(&line, &[0.0, 6.0], 0.0, LineCap::Round, 0.3, &mut cache);
    let rev_dots_60 = render_revealed(&line, &[0.0, 6.0], 0.0, LineCap::Round, 0.6, &mut cache);
    let rev_dots_end = render_revealed(&line, &[0.0, 6.0], 0.0, LineCap::Round, 0.999, &mut cache);
    assert_zero_phase_drift("dotted 0.3", &rest_dots, &rev_dots_30);
    assert_zero_phase_drift("dotted 0.6", &rest_dots, &rev_dots_60);
    assert_zero_phase_drift("dotted 0.999", &rest_dots, &rev_dots_end);
    assert!(count_ink(&rev_dots_30) < count_ink(&rev_dots_60));
    assert!(count_ink(&rev_dots_60) <= count_ink(&rev_dots_end));
}

#[test]
fn regression_decoded_pixmap_enforces_256mib_rgba8_cap() {
    use crate::images::{DecodedPixelFormat, DecodedRasterPixels, ExifOrientation};

    // 8200 x 8200 x 4 = 268,960,000 bytes > MAX_RASTER_CANVAS_BYTES (268,435,456).
    let oversized_gray = DecodedRasterPixels {
        width: 8200,
        height: 8200,
        format: DecodedPixelFormat::Gray8,
        orientation: ExifOrientation::Normal,
        pixels: Vec::new(),
    };
    let err = build_premultiplied_pixmap(&oversized_gray).unwrap_err();
    assert_eq!(err.code(), ErrorCode::RasterEmitFailed);
    assert!(
        err.to_string().contains("exceeds raster byte limit"),
        "expected byte-limit diagnostic before allocation, got: {err}"
    );

    // 16_385 x 1 exceeds MAX_RASTER_EDGE_PX (16_384).
    let oversized_edge = DecodedRasterPixels {
        width: 16_385,
        height: 1,
        format: DecodedPixelFormat::Rgba8,
        orientation: ExifOrientation::Normal,
        pixels: Vec::new(),
    };
    let edge_err = build_premultiplied_pixmap(&oversized_edge).unwrap_err();
    assert_eq!(edge_err.code(), ErrorCode::RasterEmitFailed);
    assert!(
        edge_err.to_string().contains("exceeds raster limit"),
        "expected edge-limit diagnostic before allocation, got: {edge_err}"
    );
}

#[cfg(feature = "svg")]
#[test]
fn regression_svg_pattern_tile_enforces_256mib_rgba8_cap() {
    use crate::compiler::emit::frame::{FrameState, FrameTarget, TargetOverride};

    let fonts = latin_fonts();
    let mut images = ImageAssets::new();
    // 100x100 SVG with pattern tile 900x900 userSpaceOnUse: at scale 10.0, tile is 9000x9000
    // (<= 16_384 edge limit, but 9000*9000*4 = 324 MB > 256 MiB MAX_RASTER_CANVAS_BYTES).
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
        <defs>
            <pattern id="bigpat" width="900" height="900" patternUnits="userSpaceOnUse">
                <rect width="900" height="900" fill="#dc2626"/>
            </pattern>
        </defs>
        <rect id="panel" width="100" height="100" fill="url(#bigpat)"/>
    </svg>"##;
    images.insert("pat", svg.as_slice());

    let spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 100.0 },
        "defaultTheme": "light",
        "themes": minimal_theme(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "image",
                "id": "art",
                "key": "pat",
                "fit": "contain"
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 10.0 },
        })
        .unwrap();
    let state = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::SvgElement {
                id: "art".to_owned(),
                element_id: "panel".to_owned(),
            },
            opacity: Some(0.8),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let Err(err) = session.render_frame(&page1(), Some(&state)) else {
        panic!("expected RasterEmitFailed for >256 MiB SVG pattern tile");
    };
    assert_eq!(err.code(), ErrorCode::RasterEmitFailed);
    assert!(
        err.to_string().contains("exceeds raster byte limit"),
        "expected SVG pattern byte-limit error, got: {err}"
    );
}

#[test]
fn morph_premultiplied_blend_and_scale_invariants() {
    use super::morph::{blend_pixmaps_premultiplied_in_place, scale_pixmap_premultiplied};

    // 1. Opaque red vs opaque blue at p = 0.5 -> exact [128, 0, 128, 255] with zero alpha dip.
    let mut pm_a = Pixmap::new(2, 2).unwrap();
    pm_a.fill(Color::from_rgba8(255, 0, 0, 255));
    let mut pm_b = Pixmap::new(2, 2).unwrap();
    pm_b.fill(Color::from_rgba8(0, 0, 255, 255));
    blend_pixmaps_premultiplied_in_place(&mut pm_a, &pm_b, 0.5);
    for px in pm_a.data().as_chunks::<4>().0 {
        assert_eq!(*px, [128, 0, 128, 255]);
    }

    // 2. Identical opaque pixels stay bit-identical across all progress values (zero midpoint dip).
    for step in 0..=256 {
        let p = (step as f32) / 256.0;
        let mut a = Pixmap::new(1, 1).unwrap();
        a.fill(Color::from_rgba8(29, 78, 216, 255));
        let mut b = Pixmap::new(1, 1).unwrap();
        b.fill(Color::from_rgba8(29, 78, 216, 255));
        blend_pixmaps_premultiplied_in_place(&mut a, &b, p);
        assert_eq!(a.data(), &[29, 78, 216, 255], "drift at step {step}");
    }

    // 3. Premultiplied invariant `r, g, b <= a` holds on mixed opaque and semi-transparent inputs.
    let sample_pixels: [[u8; 4]; 6] = [
        [0, 0, 0, 0],
        [1, 0, 1, 1],
        [64, 32, 128, 128],
        [127, 127, 0, 127],
        [200, 100, 50, 200],
        [255, 254, 128, 255],
    ];
    let mut base_a = Pixmap::new(sample_pixels.len() as u32, 1).unwrap();
    let mut base_b = Pixmap::new(sample_pixels.len() as u32, 1).unwrap();
    for (idx, px) in sample_pixels.iter().enumerate() {
        base_a.data_mut()[idx * 4..(idx + 1) * 4].copy_from_slice(px);
        let rev = sample_pixels[sample_pixels.len() - 1 - idx];
        base_b.data_mut()[idx * 4..(idx + 1) * 4].copy_from_slice(&rev);
    }
    for step in 0..=256 {
        let p = (step as f32) / 256.0;
        let mut work = base_a.clone();
        blend_pixmaps_premultiplied_in_place(&mut work, &base_b, p);
        for px in work.data().as_chunks::<4>().0 {
            assert!(
                px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3],
                "premultiplied invariant violated at step {step}: {px:?}"
            );
        }
    }

    // 4. `scale_pixmap_premultiplied` preserves premultiplied bounds and exact fixed-point rounding.
    let mut scaled_half = Pixmap::new(1, 1).unwrap();
    scaled_half.fill(Color::from_rgba8(255, 0, 0, 255));
    scale_pixmap_premultiplied(&mut scaled_half, 0.5);
    assert_eq!(scaled_half.data(), &[128, 0, 0, 128]);

    let mut scaled_zero = base_a.clone();
    scale_pixmap_premultiplied(&mut scaled_zero, 0.0);
    assert!(scaled_zero.data().iter().all(|&b| b == 0));

    let mut scaled_one = base_a.clone();
    scale_pixmap_premultiplied(&mut scaled_one, 1.0);
    assert_eq!(scaled_one.data(), base_a.data());

    for step in 0..=256 {
        let op = (step as f32) / 256.0;
        let mut work = base_a.clone();
        scale_pixmap_premultiplied(&mut work, op);
        for px in work.data().as_chunks::<4>().0 {
            assert!(
                px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3],
                "scale_pixmap_premultiplied violated invariant at step {step}: {px:?}"
            );
        }
    }
}

#[test]
fn morph_interpolate_mediabox_clip_handles_none_and_some_endpoints() {
    use super::morph::interpolate_mediabox_clip;

    assert_eq!(
        interpolate_mediabox_clip(None, None, 640.0, 360.0, 0.5),
        None
    );
    assert_eq!(
        interpolate_mediabox_clip(Some([218.75, 0.0, 202.5, 360.0]), None, 640.0, 360.0, 0.5),
        Some([109.375, 0.0, 421.25, 360.0])
    );
    assert_eq!(
        interpolate_mediabox_clip(None, Some([218.75, 0.0, 202.5, 360.0]), 640.0, 360.0, 0.5),
        Some([109.375, 0.0, 421.25, 360.0])
    );
    assert_eq!(
        interpolate_mediabox_clip(
            Some([0.0, 0.0, 640.0, 360.0]),
            Some([0.0, 0.0, 640.0, 360.0]),
            640.0,
            360.0,
            0.5
        ),
        None
    );
}

#[test]
fn morph_topology_pairing_order_bijection_and_session_cache() {
    use super::morph::MorphTopology;
    use crate::compiler::emit::frame::{TransitionKind, TransitionSpec};

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "id": "first",
                                "width": 60.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#ff0000" }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "only-p1",
                                "width": 60.0,
                                "height": 20.0,
                                "fill": { "type": "solid", "color": "#00ff00" }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "second",
                                "width": 60.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#0000ff" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "id": "second",
                                "width": 60.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#0000ff" }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "first",
                                "width": 60.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#ff0000" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p3",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "box",
                    "id": "all-matched",
                    "width": 100.0,
                    "height": 60.0,
                    "fill": { "type": "solid", "color": "#ff0000" }
                }
            },
            {
                "type": "page",
                "id": "p4",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "box",
                    "id": "all-matched",
                    "width": 100.0,
                    "height": 60.0,
                    "fill": { "type": "solid", "color": "#0000ff" }
                }
            }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let doc = &session.inner.doc;
    let topo = MorphTopology::build(doc, 0, 1, &ValidatedMorphOverrides::default());

    assert_eq!(topo.pairs.len(), 2);
    assert_eq!(topo.from_matched.len(), 2);
    assert_eq!(topo.to_matched.len(), 2);
    // Strict `to_page` AST pre-order: on p2, `"second"` precedes `"first"`.
    assert!(topo.pairs[0].to_node < topo.pairs[1].to_node);
    assert_eq!(
        doc.node(topo.pairs[0].to_node)
            .and_then(|n| n.element_id.as_ref())
            .map(|id| id.as_str()),
        Some("second")
    );
    assert_eq!(
        doc.node(topo.pairs[1].to_node)
            .and_then(|n| n.element_id.as_ref())
            .map(|id| id.as_str()),
        Some("first")
    );

    // Verify `RasterSession` caches topologies once per `(from_idx, to_idx)`.
    assert_eq!(session.morph_topology_cache_len(), 0);
    let p1 = page1();
    let p2 = PageSelector::Number(NonZeroU32::new(2).unwrap());
    let p3 = PageSelector::Id("p3".to_owned());
    let p4 = PageSelector::Id("p4".to_owned());
    let morph50 = TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress: 0.5,
        from_state: None,
        to_state: None,
    };

    // Fully matched solid-fill pages (p3 -> p4) allocate ZERO full-canvas transition scratch buffers.
    let _ = session.render_transition(&p3, &p4, &morph50).unwrap();
    assert_eq!(session.morph_topology_cache_len(), 1);
    assert_eq!(session.transition_scratch_allocated(), (false, false));

    // Distinct-page morph with unmatched node on p1 allocates at most one scratch buffer (`from`),
    // never `transition_to_pixmap`.
    let _ = session.render_transition(&p1, &p2, &morph50).unwrap();
    assert_eq!(session.morph_topology_cache_len(), 2);
    assert_eq!(session.transition_scratch_allocated(), (true, false));

    // Repeated `(p1, p2)` reuses cached topology without growing cache.
    let _ = session.render_transition(&p1, &p2, &morph50).unwrap();
    assert_eq!(session.morph_topology_cache_len(), 2);

    // Reverse `(p2, p1)` populates its own cache entry.
    let _ = session.render_transition(&p2, &p1, &morph50).unwrap();
    assert_eq!(session.morph_topology_cache_len(), 3);
}

#[test]
fn morph_zero_size_clipping_ancestor_hides_positive_descendant() {
    use super::morph::propagate_endpoint_states_for_test;

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    // Both clipped and unclipped zero-height Boxes wrapping a positive-size child:
    // compile() collects OVERFLOW diagnostics while still laying out every node in `LaidOutDocument`.
    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "gap": 10.0,
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "id": "clip-zero",
                            "width": 100.0,
                            "height": 0.0,
                            "clip": true,
                            "child": {
                                "type": "box",
                                "id": "inside-clipped",
                                "width": 40.0,
                                "height": 20.0,
                                "fill": { "type": "solid", "color": "#ff0000" }
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "id": "noclip-zero",
                            "width": 100.0,
                            "height": 0.0,
                            "clip": false,
                            "child": {
                                "type": "box",
                                "id": "inside-unclipped",
                                "width": 40.0,
                                "height": 20.0,
                                "fill": { "type": "solid", "color": "#0000ff" }
                            }
                        }
                    }
                ]
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let doc = compiled.doc();
    let layout = compiled.layout();
    let page = &doc.pages[0];
    let states = propagate_endpoint_states_for_test(doc, layout, page.root, None);

    let clip_zero_id = *page.node_by_element_id.get("clip-zero").unwrap();
    let inside_clipped_id = *page.node_by_element_id.get("inside-clipped").unwrap();
    let noclip_zero_id = *page.node_by_element_id.get("noclip-zero").unwrap();
    let inside_unclipped_id = *page.node_by_element_id.get("inside-unclipped").unwrap();

    assert!(states[&clip_zero_id].hidden_by_geometry);
    assert!(
        states[&inside_clipped_id].hidden_by_geometry,
        "positive-size child inside zero-height Box(clip: true) must be marked hidden_by_geometry"
    );
    assert!(states[&noclip_zero_id].hidden_by_geometry);
    assert!(
        !states[&inside_unclipped_id].hidden_by_geometry,
        "positive-size child inside zero-height Box(clip: false) must remain visible"
    );
}

#[test]
fn morph_elided_wrapper_classification_recursion_and_non_promotion() {
    use super::morph::{
        MorphActorMode, MorphTopology, propagate_endpoint_states_for_test,
        resolve_morph_frame_for_test,
    };
    use crate::compiler::emit::frame::{
        FrameState, FrameTarget, TargetOverride, TransitionKind, TransitionSpec,
        validate_frame_state,
    };

    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) Positive-size empty matched `Stack` wrapper (wrapping unpainted `Box { 80x40 }`)
    //     followed by an unmatched painted sibling: reaches `ElidedWrapper` (not hidden by
    //     zero-size gating), resolves to `None` (no painted actors), and delegates to `Fade`.
    let empty_wrap_spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "ew-a",
                "fill": { "type": "solid", "color": "#f1f5f9" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "stack",
                                "id": "empty-wrapper",
                                "children": [{
                                    "node": {
                                        "type": "box",
                                        "width": 80.0,
                                        "height": 40.0
                                    }
                                }]
                            }
                        },
                        {
                            "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "ew-b",
                "fill": { "type": "solid", "color": "#e2e8f0" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
                            "node": {
                                "type": "stack",
                                "id": "empty-wrapper",
                                "children": [{
                                    "node": {
                                        "type": "box",
                                        "width": 80.0,
                                        "height": 40.0
                                    }
                                }]
                            }
                        },
                        {
                            "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let ew_compiled = compile(&empty_wrap_spec.to_string(), &fonts, &images).unwrap();
    assert!(!ew_compiled.has_errors(), "{:?}", ew_compiled.diagnostics());
    let ew_doc = ew_compiled.doc();
    let ew_layout = ew_compiled.layout();
    let ew_from_id = *ew_doc.pages[0]
        .node_by_element_id
        .get("empty-wrapper")
        .unwrap();
    let ew_to_id = *ew_doc.pages[1]
        .node_by_element_id
        .get("empty-wrapper")
        .unwrap();
    assert_eq!(ew_layout.node(ew_from_id).unwrap().rect.width().get(), 80.0);
    assert_eq!(
        ew_layout.node(ew_from_id).unwrap().rect.height().get(),
        40.0
    );
    assert_eq!(ew_layout.node(ew_to_id).unwrap().rect.width().get(), 80.0);
    assert_eq!(ew_layout.node(ew_to_id).unwrap().rect.height().get(), 40.0);

    let ew_states_a =
        propagate_endpoint_states_for_test(ew_doc, ew_layout, ew_doc.pages[0].root, None);
    let ew_states_b =
        propagate_endpoint_states_for_test(ew_doc, ew_layout, ew_doc.pages[1].root, None);
    assert!(
        !ew_states_a[&ew_from_id].hidden_by_geometry && !ew_states_b[&ew_to_id].hidden_by_geometry,
        "positive-size empty-wrapper must reach ElidedWrapper instead of exiting via hidden_by_geometry"
    );
    let ew_topo = MorphTopology::build(ew_doc, 0, 1, &ValidatedMorphOverrides::default());
    assert_eq!(ew_topo.pairs.len(), 1);
    assert!(
        resolve_morph_frame_for_test(ew_doc, ew_layout, &ew_topo, 0, 1, None, None).is_none(),
        "only-ElidedWrapper topology must return None so Morph delegates unconditionally to Fade"
    );

    // (b) Positive-size matched `Stack` wrapper (`card-wrap`, with non-identity opacity/transform
    //     on `from_state`) enclosing ONLY a matched painted child `Box` (`card`), preceded in the
    //     `Layer` by a positive-size empty matched `Stack` (`empty-wrap`) and an unmatched green
    //     sibling `Box` (`#00ff00`):
    //     - Both wrappers MUST be classified `MorphActorMode::ElidedWrapper` (excluded from
    //       `active_excluded_from`/`active_excluded_to`).
    //     - The unmatched green sibling between `empty-wrap` and `card-wrap` MUST NOT be falsely
    //       promoted to `Foreground`.
    //     - `schedule_actors_in_subtree` MUST recurse through `card-wrap` (`ElidedWrapper`) and
    //       preserve `card-wrap`'s `from_state` opacity (0.5) and translate `(60, 20)` on `card`.
    let nested_spec = json!({
        "defaultPageSize": { "width": 240.0, "height": 140.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "wrap-a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "stack",
                                "id": "empty-wrap",
                                "children": [{
                                    "node": { "type": "box", "width": 80.0, "height": 40.0 }
                                }]
                            }
                        },
                        {
                            "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 100.0 },
                            "node": {
                                "type": "box",
                                "width": 30.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#00ff00" }
                            }
                        },
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "stack",
                                "id": "card-wrap",
                                "children": [{
                                    "node": {
                                        "type": "box",
                                        "id": "card",
                                        "width": 60.0,
                                        "height": 40.0,
                                        "fill": { "type": "solid", "color": "#ff0000" }
                                    }
                                }]
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "wrap-b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "stack",
                                "id": "empty-wrap",
                                "children": [{
                                    "node": { "type": "box", "width": 80.0, "height": 40.0 }
                                }]
                            }
                        },
                        {
                            "inset": { "top": 24.0, "right": 0.0, "bottom": 0.0, "left": 35.0 },
                            "node": {
                                "type": "box",
                                "width": 30.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#00ff00" }
                            }
                        },
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "stack",
                                "id": "card-wrap",
                                "children": [{
                                    "node": {
                                        "type": "box",
                                        "id": "card",
                                        "width": 60.0,
                                        "height": 40.0,
                                        "fill": { "type": "solid", "color": "#0000ff" }
                                    }
                                }]
                            }
                        }
                    ]
                }
            }
        ]
    });
    let nested_compiled = compile(&nested_spec.to_string(), &fonts, &images).unwrap();
    assert!(
        !nested_compiled.has_errors(),
        "{:?}",
        nested_compiled.diagnostics()
    );
    let doc = nested_compiled.doc();
    let layout = nested_compiled.layout();

    let from_state = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Node {
                id: "card-wrap".to_owned(),
            },
            opacity: Some(0.5),
            transform: Some(Transform2D {
                translate_x: 60.0,
                translate_y: 20.0,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let validated_from = validate_frame_state(doc, 0, (240.0, 140.0), &from_state).unwrap();
    let topo = MorphTopology::build(doc, 0, 1, &ValidatedMorphOverrides::default());
    let resolved =
        resolve_morph_frame_for_test(doc, layout, &topo, 0, 1, Some(&validated_from), None)
            .expect("card actor must produce a ResolvedMorphFrame");

    let empty_wrap_from = *doc.pages[0].node_by_element_id.get("empty-wrap").unwrap();
    let empty_wrap_to = *doc.pages[1].node_by_element_id.get("empty-wrap").unwrap();
    let card_wrap_from = *doc.pages[0].node_by_element_id.get("card-wrap").unwrap();
    let card_wrap_to = *doc.pages[1].node_by_element_id.get("card-wrap").unwrap();
    let card_from = *doc.pages[0].node_by_element_id.get("card").unwrap();
    let card_to = *doc.pages[1].node_by_element_id.get("card").unwrap();

    // Verify positive dimensions on both wrappers.
    assert!(layout.node(card_wrap_from).unwrap().rect.width().get() > 0.0);
    assert!(layout.node(card_wrap_to).unwrap().rect.height().get() > 0.0);

    // Direct structural assertions (removing elision immediately breaks all of these).
    assert_eq!(
        resolved.actors_by_to_node[&empty_wrap_to].mode,
        MorphActorMode::ElidedWrapper
    );
    assert_eq!(
        resolved.actors_by_to_node[&card_wrap_to].mode,
        MorphActorMode::ElidedWrapper
    );
    assert_eq!(
        resolved.actors_by_to_node[&card_to].mode,
        MorphActorMode::VectorBox
    );
    assert!(!resolved.active_excluded_from.contains(&empty_wrap_from));
    assert!(!resolved.active_excluded_to.contains(&empty_wrap_to));
    assert!(!resolved.active_excluded_from.contains(&card_wrap_from));
    assert!(!resolved.active_excluded_to.contains(&card_wrap_to));
    assert!(resolved.active_excluded_from.contains(&card_from));
    assert!(resolved.active_excluded_to.contains(&card_to));
    assert!(
        resolved.plan_from.foreground_roots.is_empty(),
        "elided empty-wrap must not promote subsequent unmatched sibling on Page A"
    );
    assert!(
        resolved.plan_to.foreground_roots.is_empty(),
        "elided empty-wrap must not promote subsequent unmatched sibling on Page B"
    );

    // Render and verify pixels: recursion through `ElidedWrapper`, wrapper opacity/transform
    // preservation, and `Behind` z-order of siblings after `empty-wrap`.
    let mut session = nested_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let pa = PageSelector::Id("wrap-a".to_owned());
    let pb = PageSelector::Id("wrap-b".to_owned());

    // At p=0.5: card moves from wrapper-shifted [80,40,140,80] (opacity 0.5) to [20,20,80,60] (1.0)
    // -> midpoint [50,30,110,70]. Sample (75, 50) sits cleanly over white (outside both green boxes).
    // Premul blend: 0.5*[128,0,0,128] + 0.5*[0,0,255,255] = [64,0,128,192] over white -> [127,63,191,255].
    let f50 = session
        .render_transition(
            &pa,
            &pb,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(from_state.clone()),
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&f50);
    let mid_px = pixel_at(&f50, 75, 50);
    assert!(
        (124..=130).contains(&mid_px[0])
            && (60..=66).contains(&mid_px[1])
            && (188..=194).contains(&mid_px[2]),
        "elided wrapper must recurse to child card and preserve 0.5 wrapper opacity + transform, got {mid_px:?}"
    );
    // Resting un-translated top-left (30, 30) is outside midpoint [50..110, 30..70] -> pure white.
    assert_eq!(pixel_at(&f50, 30, 30), [255, 255, 255, 255]);

    // At p=0.8: card is at [32..92, 24..64] overlapping Page B's green sibling [35..65, 24..64] at (50, 44).
    // Because `empty-wrap` is elided, green stays in Behind, so card (alpha ~0.90) dominates: B > 195, G < 40.
    // If `empty-wrap` were not elided, green (alpha_b = 0.69) would promote to Foreground -> G > 170, B < 80!
    let f80 = session
        .render_transition(
            &pa,
            &pb,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.8,
                from_state: Some(from_state.clone()),
                to_state: None,
            },
        )
        .unwrap();
    let overlap_b = pixel_at(&f80, 50, 44);
    assert!(
        overlap_b[2] > 195 && overlap_b[1] < 40,
        "elided empty-wrap must keep subsequent green sibling in Behind on Page B (got {overlap_b:?})"
    );

    // At p=0.2: card is at [68..128, 36..76] overlapping Page A's green sibling [100..130, 40..80] at (115, 55).
    // In Behind: R > G (~[133, 102, 82]); if falsely promoted to Foreground: G > 180 && R < 60.
    let f20 = session
        .render_transition(
            &pa,
            &pb,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.2,
                from_state: Some(from_state),
                to_state: None,
            },
        )
        .unwrap();
    let overlap_a = pixel_at(&f20, 115, 55);
    assert!(
        overlap_a[0] > overlap_a[1] && overlap_a[1] < 130,
        "elided empty-wrap must keep subsequent green sibling in Behind on Page A (got {overlap_a:?})"
    );
}

#[test]
fn morph_diagram_foreground_classification_and_matched_label_rules() {
    use super::morph::{MorphTopology, resolve_morph_frame_for_test};

    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 220.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "diag-unmatched-labels",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "diagram",
                    "id": "diag-fg",
                    "child": {
                        "type": "layer",
                        "children": [
                            {
                                "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                                "node": { "type": "box", "anchor": "a", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 270.0 },
                                "node": { "type": "box", "anchor": "b", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                                "node": { "type": "box", "anchor": "hub", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 240.0 },
                                "node": { "type": "box", "anchor": "t0", "width": 40.0, "height": 24.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 170.0, "right": 0.0, "bottom": 0.0, "left": 240.0 },
                                "node": { "type": "box", "anchor": "t1", "width": 40.0, "height": 24.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 15.0, "right": 0.0, "bottom": 0.0, "left": 100.0 },
                                "node": { "type": "box", "id": "hero", "width": 120.0, "height": 50.0, "fill": { "type": "solid", "color": "#2563eb" } }
                            }
                        ]
                    },
                    "connectors": [
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right" },
                            "to": { "anchor": "b", "side": "left" },
                            "stroke": { "weight": 6.0, "color": "#dc2626", "style": "solid" },
                            "labels": [{
                                "at": 0.5,
                                "node": { "type": "box", "id": "edge-lbl", "width": 32.0, "height": 18.0, "fill": { "type": "solid", "color": "#16a34a" } }
                            }]
                        },
                        {
                            "type": "bus",
                            "from": { "anchor": "hub", "side": "right" },
                            "bend": { "type": "offset", "value": 40.0 },
                            "stroke": { "weight": 4.0, "color": "#dc2626", "style": "solid" },
                            "labels": [{
                                "at": 0.5,
                                "node": { "type": "box", "id": "bus-trunk-lbl", "width": 24.0, "height": 14.0, "fill": { "type": "solid", "color": "#16a34a" } }
                            }],
                            "branches": [
                                {
                                    "to": { "anchor": "t0", "side": "left" },
                                    "labels": [{
                                        "at": 0.5,
                                        "node": { "type": "box", "id": "bus-branch-lbl", "width": 24.0, "height": 14.0, "fill": { "type": "solid", "color": "#16a34a" } }
                                    }]
                                },
                                { "to": { "anchor": "t1", "side": "left" } }
                            ]
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "diag-matched-label",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "diagram",
                    "id": "diag-behind",
                    "child": {
                        "type": "layer",
                        "children": [
                            {
                                "inset": { "top": 45.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                                "node": { "type": "box", "anchor": "a", "width": 40.0, "height": 50.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 45.0, "right": 0.0, "bottom": 0.0, "left": 270.0 },
                                "node": { "type": "box", "anchor": "b", "width": 40.0, "height": 50.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                                "node": { "type": "box", "id": "hero", "width": 40.0, "height": 60.0, "fill": { "type": "solid", "color": "#2563eb" } }
                            }
                        ]
                    },
                    "connectors": [{
                        "type": "edge",
                        "from": { "anchor": "a", "side": "right" },
                        "to": { "anchor": "b", "side": "left" },
                        "stroke": { "weight": 8.0, "color": "#dc2626", "style": "solid" },
                        "labels": [
                            {
                                "at": 0.5,
                                "node": { "type": "box", "id": "matched-pill", "width": 44.0, "height": 26.0, "fill": { "type": "solid", "color": "#16a34a" } }
                            },
                            {
                                "at": 0.85,
                                "node": { "type": "box", "id": "other-lbl", "width": 24.0, "height": 20.0, "fill": { "type": "solid", "color": "#f59e0b" } }
                            }
                        ]
                    }]
                }
            },
            {
                "type": "page",
                "id": "target-page",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                            "node": { "type": "box", "id": "hero", "width": 40.0, "height": 60.0, "fill": { "type": "solid", "color": "#2563eb" } }
                        },
                        {
                            "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 138.0 },
                            "node": { "type": "box", "id": "matched-pill", "width": 44.0, "height": 26.0, "fill": { "type": "solid", "color": "#16a34a" } }
                        }
                    ]
                }
            }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let doc = compiled.doc();
    let layout = compiled.layout();

    // Case 1: Unmatched Diagram (`diag-fg`) with matched child `hero` and ONLY unmatched labels
    // promotes both connectors and all Edge/Bus unmatched labels into Foreground.
    let topo_fg = MorphTopology::build(doc, 0, 2, &ValidatedMorphOverrides::default());
    let res_fg = resolve_morph_frame_for_test(doc, layout, &topo_fg, 0, 2, None, None).unwrap();
    let diag_fg_id = *doc.pages[0].node_by_element_id.get("diag-fg").unwrap();
    let edge_lbl_id = *doc.pages[0].node_by_element_id.get("edge-lbl").unwrap();
    let bus_trunk_id = *doc.pages[0]
        .node_by_element_id
        .get("bus-trunk-lbl")
        .unwrap();
    let bus_branch_id = *doc.pages[0]
        .node_by_element_id
        .get("bus-branch-lbl")
        .unwrap();
    assert!(
        res_fg
            .plan_from
            .foreground_diagram_connectors
            .contains(&diag_fg_id),
        "unmatched diagram with matched child and no matched labels must promote connectors to Foreground"
    );
    assert!(res_fg.plan_from.foreground_ancestors.contains(&diag_fg_id));
    assert!(res_fg.plan_from.foreground_roots.contains(&edge_lbl_id));
    assert!(res_fg.plan_from.foreground_roots.contains(&bus_trunk_id));
    assert!(res_fg.plan_from.foreground_roots.contains(&bus_branch_id));

    // Case 2: Unmatched Diagram (`diag-behind`) with matched child `hero` AND matched connector
    // label `matched-pill` keeps connectors in Behind (`any_label_matched`), excludes `matched-pill`,
    // and still promotes sibling unmatched label `other-lbl` to Foreground.
    let topo_behind = MorphTopology::build(doc, 1, 2, &ValidatedMorphOverrides::default());
    let res_behind =
        resolve_morph_frame_for_test(doc, layout, &topo_behind, 1, 2, None, None).unwrap();
    let diag_behind_id = *doc.pages[1].node_by_element_id.get("diag-behind").unwrap();
    let matched_pill_id = *doc.pages[1].node_by_element_id.get("matched-pill").unwrap();
    let other_lbl_id = *doc.pages[1].node_by_element_id.get("other-lbl").unwrap();
    assert!(
        !res_behind
            .plan_from
            .foreground_diagram_connectors
            .contains(&diag_behind_id),
        "any_label_matched must keep diagram connectors in Behind so they never strike through matched labels"
    );
    assert!(res_behind.active_excluded_from.contains(&matched_pill_id));
    assert!(
        !res_behind
            .plan_from
            .foreground_roots
            .contains(&matched_pill_id)
    );
    assert!(
        res_behind
            .plan_from
            .foreground_roots
            .contains(&other_lbl_id)
    );
}

#[test]
fn morph_vector_color_and_rounded_rect_containment_unit_invariants() {
    use super::morph::{is_bbox_contained_in_rounded_rect, lerp_premul_rgba_weighted};

    let transparent = rgba(0, 0, 0, 0);
    let red = rgba(255, 0, 0, 255);
    let blue = rgba(0, 0, 255, 255);

    // Zero-dark-fringe fade from transparent to solid red: RGB stays pure (255, 0, 0), alpha = 128.
    assert_eq!(
        lerp_premul_rgba_weighted(transparent, 1.0, red, 1.0, 0.5),
        rgba(255, 0, 0, 128)
    );
    assert_eq!(
        lerp_premul_rgba_weighted(red, 1.0, transparent, 1.0, 0.5),
        rgba(255, 0, 0, 128)
    );
    // Equal-opacity opaque red <-> blue at p = 0.5 matches exact / 256 fixed-point rounding.
    assert_eq!(
        lerp_premul_rgba_weighted(red, 1.0, blue, 1.0, 0.5),
        rgba(128, 0, 128, 255)
    );
    // Both transparent yields transparent zero.
    assert_eq!(
        lerp_premul_rgba_weighted(transparent, 1.0, transparent, 1.0, 0.5),
        transparent
    );
    // Inside opacity layer: eff_op_a = 0.5, eff_op_b = 1.0, p = 0.5 -> op_p = 0.75,
    // wa_scale = 2/3, wb_scale = 4/3 -> out_a = 1.0 (255), r = 1/3 (85), b = 2/3 (170).
    let op_p = 0.75_f64;
    assert_eq!(
        lerp_premul_rgba_weighted(red, 0.5 / op_p, blue, 1.0 / op_p, 0.5),
        rgba(85, 0, 170, 255)
    );

    // Exact rounded-rect containment tests.
    let clip_rect = [0.0_f32, 0.0, 100.0, 100.0];
    // Sharp rect (r = 0): exact boundary + 1e-4 tolerance passes, beyond fails.
    assert!(is_bbox_contained_in_rounded_rect(
        [0.0, 0.0, 100.0, 100.0],
        clip_rect,
        0.0
    ));
    assert!(!is_bbox_contained_in_rounded_rect(
        [-0.01, 0.0, 100.0, 100.0],
        clip_rect,
        0.0
    ));
    assert!(!is_bbox_contained_in_rounded_rect(
        [0.0, 0.0, 100.01, 100.0],
        clip_rect,
        0.0
    ));
    // Rounded corners (r = 20): full box fails corner distance (28.284 > 20),
    // [5..95] fails (21.213 > 20), [6..94] passes (19.799 <= 20),
    // straight-edge touch [20..80, 0..100] passes!
    assert!(!is_bbox_contained_in_rounded_rect(
        [0.0, 0.0, 100.0, 100.0],
        clip_rect,
        20.0
    ));
    assert!(!is_bbox_contained_in_rounded_rect(
        [5.0, 5.0, 95.0, 95.0],
        clip_rect,
        20.0
    ));
    assert!(is_bbox_contained_in_rounded_rect(
        [6.0, 6.0, 94.0, 94.0],
        clip_rect,
        20.0
    ));
    assert!(is_bbox_contained_in_rounded_rect(
        [20.0, 0.0, 80.0, 100.0],
        clip_rect,
        20.0
    ));
    // Non-positive or non-finite clip fails safely.
    assert!(!is_bbox_contained_in_rounded_rect(
        [10.0, 10.0, 20.0, 20.0],
        [0.0, 0.0, 0.0, 100.0],
        0.0
    ));
    assert!(!is_bbox_contained_in_rounded_rect(
        [f32::NAN, 10.0, 20.0, 20.0],
        clip_rect,
        10.0
    ));
}

#[test]
fn morph_vector_actor_mode_classification_and_strict_page_pt_gate() {
    use super::morph::{MorphActorMode, MorphTopology, resolve_morph_frame_for_test};
    use crate::compiler::emit::frame::{
        FrameState, FrameTarget, TargetOverride, validate_frame_state,
    };

    let fonts = latin_fonts();
    let img_a_bytes = make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Big, 1);
    let img_b_bytes = make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Big, 3);
    let mut images = ImageAssets::new();
    images.insert("img_a", img_a_bytes);
    images.insert("img_b", img_b_bytes);
    #[cfg(feature = "svg")]
    images.insert(
        "vec_svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 40 40">
          <rect id="bg" x="0" y="0" width="40" height="40" fill="#2563eb"/>
        </svg>"##
            .as_slice(),
    );

    let mut themes = minimal_theme();
    themes["light"]["textStyles"]["bodyLink"] = json!({
        "fontRole": "sans",
        "size": 14.0,
        "weight": 400,
        "leading": 18.0,
        "color": "ink",
        "linkColor": "blue",
        "linkUnderline": true
    });
    themes["light"]["tableStyles"]["simple"] = json!({
        "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
        "headerPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
        "valign": "center",
        "textStyle": "body",
        "headerTextStyle": "bold",
        "sectionTextStyle": "bold",
        "subtotalTextStyle": "body",
        "totalTextStyle": "bold",
        "baseFill": { "type": "solid", "color": "bg" },
        "headerFill": { "type": "solid", "color": "bg" },
        "stripeFill": { "type": "solid", "color": "bg" },
        "sectionFill": { "type": "solid", "color": "bg" },
        "subtotalFill": { "type": "solid", "color": "bg" },
        "totalFill": { "type": "solid", "color": "bg" },
        "topRule": { "type": "solid", "weight": 0.5, "color": "ink" },
        "headerBottom": { "type": "solid", "weight": 0.5, "color": "ink" },
        "rowRule": { "type": "solid", "weight": 0.5, "color": "ink" },
        "totalTop": { "type": "solid", "weight": 0.5, "color": "ink" },
        "bottomRule": { "type": "solid", "weight": 0.5, "color": "ink" },
        "colRule": { "type": "solid", "weight": 0.5, "color": "ink" }
    });

    let page_a_children = vec![
        json!({
            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "id": "vbox",
                "width": 60.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": "#ff0000" }
            }
        }),
        json!({
            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
            "node": {
                "type": "box",
                "id": "vbox-interior",
                "width": 80.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": "#dbeafe" },
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Inner" }]
                }
            }
        }),
        json!({
            "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "id": "img-ok", "key": "img_a", "fit": "cover" }
            }
        }),
        json!({
            "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 60.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "id": "img-diff-asset", "key": "img_a", "fit": "contain" }
            }
        }),
        json!({
            "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 110.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "id": "img-bad-fit", "key": "img_a", "fit": "fill" }
            }
        }),
        json!({
            "inset": { "top": 110.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 24.0,
                "child": {
                    "type": "text",
                    "id": "txt-direct",
                    "textStyle": "body",
                    "align": "start",
                    "runs": [{ "type": "text", "text": "Hello" }]
                }
            }
        }),
        json!({
            "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 36.0,
                "child": {
                    "type": "text",
                    "id": "txt-xfade",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Small" }]
                }
            }
        }),
        json!({
            "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 10.0,
                "height": 24.0,
                "align": "stretch",
                "child": {
                    "type": "text",
                    "id": "txt-empty-ul",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "      " }]
                }
            }
        }),
        json!({
            "inset": { "top": 210.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 24.0,
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "text",
                    "id": "txt-empty-plain",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "" }]
                }
            }
        }),
        json!({
            "inset": { "top": 276.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "text",
                "id": "txt-empty-loose",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "" }]
            }
        }),
        json!({
            "inset": { "top": 240.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 100.0,
                "height": 10.0,
                "child": {
                    "type": "rule",
                    "id": "vrule",
                    "direction": "horizontal",
                    "weight": 2.0,
                    "color": "#ff0000"
                }
            }
        }),
        json!({
            "inset": { "top": 260.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "id": "kind-flip",
                "width": 40.0,
                "height": 10.0,
                "fill": { "type": "solid", "color": "#ff0000" }
            }
        }),
        json!({
            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 60.0,
                "child": {
                    "type": "table",
                    "id": "tbl",
                    "tableStyle": "simple",
                    "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
                    "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "A" }] }] }]
                }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "inset": { "top": 100.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "id": "svg-img", "key": "vec_svg", "fit": "contain" }
            }
        }),
    ];

    let page_b_children = vec![
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "id": "vbox",
                "width": 80.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": "#0000ff" }
            }
        }),
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 110.0 },
            "node": {
                "type": "box",
                "id": "vbox-interior",
                "width": 80.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": "#dbeafe" }
            }
        }),
        json!({
            "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "width": 60.0,
                "height": 40.0,
                "child": { "type": "image", "id": "img-ok", "key": "img_a", "fit": "contain" }
            }
        }),
        json!({
            "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 90.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "id": "img-diff-asset", "key": "img_b", "fit": "contain" }
            }
        }),
        json!({
            "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "id": "img-bad-fit", "key": "img_a", "fit": "cover" }
            }
        }),
        json!({
            "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 24.0,
                "child": {
                    "type": "text",
                    "id": "txt-direct",
                    "textStyle": "body",
                    "align": "end",
                    "runs": [{
                        "type": "span",
                        "style": { "color": "#0000ff" },
                        "runs": [{ "type": "text", "text": "Hello" }]
                    }]
                }
            }
        }),
        json!({
            "inset": { "top": 150.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 40.0,
                "child": {
                    "type": "text",
                    "id": "txt-xfade",
                    "textStyle": "serifDisplay",
                    "runs": [{ "type": "text", "text": "Large" }]
                }
            }
        }),
        json!({
            "inset": { "top": 190.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 24.0,
                "child": {
                    "type": "text",
                    "id": "txt-empty-ul",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Visible" }]
                }
            }
        }),
        json!({
            "inset": { "top": 220.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 24.0,
                "child": {
                    "type": "text",
                    "id": "txt-empty-plain",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Visible" }]
                }
            }
        }),
        json!({
            "inset": { "top": 276.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "text",
                "id": "txt-empty-loose",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Hi" }]
            }
        }),
        json!({
            "inset": { "top": 240.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
            "node": {
                "type": "box",
                "width": 10.0,
                "height": 40.0,
                "child": {
                    "type": "rule",
                    "id": "vrule",
                    "direction": "vertical",
                    "weight": 4.0,
                    "color": "#0000ff",
                    "style": "dashed"
                }
            }
        }),
        json!({
            "inset": { "top": 260.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 10.0,
                "child": {
                    "type": "rule",
                    "id": "kind-flip",
                    "direction": "horizontal",
                    "weight": 2.0,
                    "color": "#0000ff"
                }
            }
        }),
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 60.0,
                "child": {
                    "type": "table",
                    "id": "tbl",
                    "tableStyle": "simple",
                    "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
                    "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "B" }] }] }]
                }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 240.0 },
            "node": {
                "type": "box",
                "width": 60.0,
                "height": 60.0,
                "child": { "type": "image", "id": "svg-img", "key": "vec_svg", "fit": "contain" }
            }
        }),
    ];

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 300.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "p1", "root": { "type": "layer", "children": page_a_children } },
            { "type": "page", "id": "p2", "root": { "type": "layer", "children": page_b_children } },
            {
                "type": "page",
                "id": "p3-diff-size",
                "size": { "width": 400.0, "height": 300.0 },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": { "type": "box", "id": "vbox", "width": 60.0, "height": 40.0, "fill": { "type": "solid", "color": "#00ff00" } }
                        },
                        {
                            "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": { "type": "box", "width": 40.0, "height": 40.0, "child": { "type": "image", "id": "img-ok", "key": "img_a", "fit": "cover" } }
                        },
                        {
                            "inset": { "top": 110.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": { "type": "box", "width": 120.0, "height": 24.0, "child": { "type": "text", "id": "txt-direct", "textStyle": "body", "runs": [{ "type": "text", "text": "Hello" }] } }
                        },
                        {
                            "inset": { "top": 240.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": { "type": "box", "width": 100.0, "height": 10.0, "child": { "type": "rule", "id": "vrule", "direction": "horizontal", "weight": 2.0, "color": "#ff0000" } }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let doc = compiled.doc();
    let layout = compiled.layout();

    let mut doc_with_ul = doc.clone();
    let mut layout_with_ul = layout.clone();
    let empty_ul_from = *doc_with_ul.pages[0]
        .node_by_element_id
        .get("txt-empty-ul")
        .unwrap();
    if let crate::compiler::bind::BoundNode::Text(bt) =
        &mut doc_with_ul.nodes_mut()[empty_ul_from.as_usize()].kind
    {
        bt.runs[0].style.underline = true;
    }
    if let crate::compiler::layout::LaidOutNodeKind::Text(para) =
        &mut layout_with_ul.nodes_mut()[empty_ul_from.as_usize()].kind
    {
        for line in &mut para.lines {
            line.visible_advance = Pt::ZERO;
        }
    }

    let topo_same = MorphTopology::build(&doc_with_ul, 0, 1, &ValidatedMorphOverrides::default());
    let resolved =
        resolve_morph_frame_for_test(&doc_with_ul, &layout_with_ul, &topo_same, 0, 1, None, None)
            .unwrap();
    let mode_of = |res: &super::morph::ResolvedMorphFrame, id: &str, page_idx: usize| {
        let to_node = *doc_with_ul.pages[page_idx]
            .node_by_element_id
            .get(id)
            .unwrap();
        res.actors_by_to_node[&to_node].mode
    };

    assert_eq!(mode_of(&resolved, "vbox", 1), MorphActorMode::VectorBox);
    let vbox_id = *doc.pages[1].node_by_element_id.get("vbox").unwrap();
    assert!(!resolved.actors_by_to_node[&vbox_id].has_unmatched_interior_from);
    assert!(!resolved.actors_by_to_node[&vbox_id].has_unmatched_interior_to);

    let vbox_int_id = *doc.pages[1]
        .node_by_element_id
        .get("vbox-interior")
        .unwrap();
    assert_eq!(
        resolved.actors_by_to_node[&vbox_int_id].mode,
        MorphActorMode::VectorBox
    );
    assert!(resolved.actors_by_to_node[&vbox_int_id].has_unmatched_interior_from);
    assert!(!resolved.actors_by_to_node[&vbox_int_id].has_unmatched_interior_to);

    assert_eq!(mode_of(&resolved, "img-ok", 1), MorphActorMode::VectorImage);
    assert_eq!(
        mode_of(&resolved, "img-diff-asset", 1),
        MorphActorMode::ViewTransition
    );
    assert_eq!(
        mode_of(&resolved, "img-bad-fit", 1),
        MorphActorMode::ViewTransition
    );
    assert_eq!(
        mode_of(&resolved, "txt-direct", 1),
        MorphActorMode::VectorTextDirect
    );
    assert_eq!(
        mode_of(&resolved, "txt-xfade", 1),
        MorphActorMode::VectorTextCrossFade
    );
    assert_eq!(
        mode_of(&resolved, "txt-empty-ul", 1),
        MorphActorMode::ViewTransition
    );
    assert_eq!(
        mode_of(&resolved, "txt-empty-plain", 1),
        MorphActorMode::VectorTextCrossFade
    );
    let empty_loose_from = *doc_with_ul.pages[0]
        .node_by_element_id
        .get("txt-empty-loose")
        .unwrap();
    let empty_loose_to = *doc_with_ul.pages[1]
        .node_by_element_id
        .get("txt-empty-loose")
        .unwrap();
    assert!(
        !resolved.actors_by_to_node.contains_key(&empty_loose_to),
        "loose empty text culled by hidden_by_geometry must be excluded from matched actors"
    );
    assert!(!resolved.active_excluded_from.contains(&empty_loose_from));
    assert!(!resolved.active_excluded_to.contains(&empty_loose_to));
    assert_eq!(mode_of(&resolved, "vrule", 1), MorphActorMode::VectorRule);
    assert_eq!(
        mode_of(&resolved, "kind-flip", 1),
        MorphActorMode::ViewTransition
    );
    assert_eq!(mode_of(&resolved, "tbl", 1), MorphActorMode::ViewTransition);

    #[cfg(feature = "svg")]
    assert_eq!(
        mode_of(&resolved, "svg-img", 1),
        MorphActorMode::VectorImage
    );

    // Differing-size pages gate ALL vector modes to ViewTransition.
    let topo_diff = MorphTopology::build(doc, 0, 2, &ValidatedMorphOverrides::default());
    let res_diff = resolve_morph_frame_for_test(doc, layout, &topo_diff, 0, 2, None, None).unwrap();
    for id in ["vbox", "img-ok", "txt-direct", "vrule"] {
        assert_eq!(
            mode_of(&res_diff, id, 2),
            MorphActorMode::ViewTransition,
            "differing-size page must gate `{id}` to ViewTransition"
        );
    }

    // Non-unit endpoint scale, partial stroke_reveal, and active svg_overrides gate to ViewTransition,
    // while pure translation and resting stroke_reveal == 1.0 stay in vector modes.
    let overrides = vec![
        TargetOverride {
            target: FrameTarget::Node {
                id: "vbox".to_owned(),
            },
            opacity: None,
            transform: Some(Transform2D {
                scale_x: 1.25,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        },
        TargetOverride {
            target: FrameTarget::Node {
                id: "txt-direct".to_owned(),
            },
            opacity: None,
            transform: Some(Transform2D {
                translate_x: 12.0,
                translate_y: -4.0,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        },
        TargetOverride {
            target: FrameTarget::Node {
                id: "vrule".to_owned(),
            },
            opacity: None,
            transform: None,
            wipe: None,
            stroke_reveal: Some(StrokeReveal {
                progress: 0.5,
                fill_mode: None,
                order: None,
            }),
        },
        #[cfg(feature = "svg")]
        TargetOverride {
            target: FrameTarget::SvgElement {
                id: "svg-img".to_owned(),
                element_id: "bg".to_owned(),
            },
            opacity: Some(0.5),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        },
    ];

    let gated_state = FrameState {
        overrides,
        ..Default::default()
    };
    let v_from = validate_frame_state(doc, 0, (360.0, 300.0), &gated_state).unwrap();
    let res_gated =
        resolve_morph_frame_for_test(doc, layout, &topo_same, 0, 1, Some(&v_from), None).unwrap();
    assert_eq!(
        mode_of(&res_gated, "vbox", 1),
        MorphActorMode::ViewTransition
    );
    assert_eq!(
        mode_of(&res_gated, "txt-direct", 1),
        MorphActorMode::VectorTextDirect
    );
    assert_eq!(
        mode_of(&res_gated, "vrule", 1),
        MorphActorMode::ViewTransition
    );
    #[cfg(feature = "svg")]
    assert_eq!(
        mode_of(&res_gated, "svg-img", 1),
        MorphActorMode::ViewTransition
    );

    // Resting stroke_reveal == 1.0 remains VectorRule.
    let resting_sr = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Node {
                id: "vrule".to_owned(),
            },
            opacity: None,
            transform: None,
            wipe: None,
            stroke_reveal: Some(StrokeReveal {
                progress: 1.0,
                fill_mode: None,
                order: None,
            }),
        }],
        ..Default::default()
    };
    let v_rest = validate_frame_state(doc, 0, (360.0, 300.0), &resting_sr).unwrap();
    let res_rest =
        resolve_morph_frame_for_test(doc, layout, &topo_same, 0, 1, Some(&v_rest), None).unwrap();
    assert_eq!(mode_of(&res_rest, "vrule", 1), MorphActorMode::VectorRule);
}

#[test]
fn morph_vector_clip_resolution_matched_contained_and_one_sided_unit() {
    use super::morph::{
        ActorClipResolution, MorphTopology, resolve_actor_clips_for_test,
        resolve_morph_frame_for_test,
    };

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 220.0 },
        "themes": minimal_theme(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "root": {
                    "type": "layer",
                    "children": [
                        // Nested matched clip containers around `nested-child`.
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "id": "outer-clip",
                                "width": 100.0,
                                "height": 100.0,
                                "radius": 20.0,
                                "clip": true,
                                "child": {
                                    "type": "box",
                                    "id": "inner-clip",
                                    "width": 80.0,
                                    "height": 80.0,
                                    "radius": 10.0,
                                    "clip": true,
                                    "child": {
                                        "type": "box",
                                        "id": "nested-child",
                                        "width": 80.0,
                                        "height": 80.0,
                                        "fill": { "type": "solid", "color": "#2563eb" }
                                    }
                                }
                            }
                        },
                        // Contained unmatched clip around `contained-child` (padded 16pt inside r=10).
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 120.0 },
                            "node": {
                                "type": "box",
                                "width": 80.0,
                                "height": 80.0,
                                "radius": 10.0,
                                "clip": true,
                                "padding": { "top": 16.0, "right": 16.0, "bottom": 16.0, "left": 16.0 },
                                "child": {
                                    "type": "box",
                                    "id": "contained-child",
                                    "width": 40.0,
                                    "height": 40.0,
                                    "fill": { "type": "solid", "color": "#16a34a" }
                                }
                            }
                        },
                        // Corner-only cropped unmatched clip around `corner-cropped`.
                        {
                            "inset": { "top": 110.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "width": 80.0,
                                "height": 80.0,
                                "radius": 24.0,
                                "clip": true,
                                "child": {
                                    "type": "box",
                                    "id": "corner-cropped",
                                    "width": 80.0,
                                    "height": 80.0,
                                    "fill": { "type": "solid", "color": "#dc2626" }
                                }
                            }
                        },
                        // Opposing unpaired cropping clips on both pages around `opposing-child`.
                        {
                            "inset": { "top": 110.0, "right": 0.0, "bottom": 0.0, "left": 120.0 },
                            "node": {
                                "type": "box",
                                "width": 60.0,
                                "height": 60.0,
                                "radius": 16.0,
                                "clip": true,
                                "child": {
                                    "type": "box",
                                    "id": "opposing-child",
                                    "width": 60.0,
                                    "height": 60.0,
                                    "fill": { "type": "solid", "color": "#f59e0b" }
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
                            "node": {
                                "type": "box",
                                "id": "outer-clip",
                                "width": 120.0,
                                "height": 120.0,
                                "radius": 4.0,
                                "clip": true,
                                "child": {
                                    "type": "box",
                                    "id": "inner-clip",
                                    "width": 100.0,
                                    "height": 100.0,
                                    "radius": 2.0,
                                    "clip": true,
                                    "child": {
                                        "type": "box",
                                        "id": "nested-child",
                                        "width": 100.0,
                                        "height": 100.0,
                                        "fill": { "type": "solid", "color": "#2563eb" }
                                    }
                                }
                            }
                        },
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 240.0 },
                            "node": {
                                "type": "box",
                                "id": "contained-child",
                                "width": 40.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#16a34a" }
                            }
                        },
                        {
                            "inset": { "top": 110.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "id": "corner-cropped",
                                "width": 80.0,
                                "height": 80.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        },
                        {
                            "inset": { "top": 110.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
                            "node": {
                                "type": "box",
                                "width": 80.0,
                                "height": 80.0,
                                "radius": 8.0,
                                "clip": true,
                                "child": {
                                    "type": "box",
                                    "id": "opposing-child",
                                    "width": 80.0,
                                    "height": 80.0,
                                    "fill": { "type": "solid", "color": "#f59e0b" }
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let doc = compiled.doc();
    let layout = compiled.layout();
    let topo = MorphTopology::build(doc, 0, 1, &ValidatedMorphOverrides::default());
    let resolved = resolve_morph_frame_for_test(doc, layout, &topo, 0, 1, None, None).unwrap();

    let to_id = |name: &str| *doc.pages[1].node_by_element_id.get(name).unwrap();

    // `outer-clip` never clips itself.
    assert_eq!(
        resolve_actor_clips_for_test(doc, layout, &resolved, to_id("outer-clip"), None, None, 0.5),
        Some(ActorClipResolution::Unclipped)
    );

    // `nested-child` gets 2 matched interpolated clips (outer: [20,20,110,110] r=12; inner: [20,20,90,90] r=6).
    assert_eq!(
        resolve_actor_clips_for_test(
            doc,
            layout,
            &resolved,
            to_id("nested-child"),
            None,
            None,
            0.5
        ),
        Some(ActorClipResolution::Clips(vec![
            ([20.0, 20.0, 110.0, 110.0], 12.0),
            ([20.0, 20.0, 90.0, 90.0], 6.0),
        ]))
    );

    // Contained one-sided clip promotes cleanly to page space with zero clip masks.
    assert_eq!(
        resolve_actor_clips_for_test(
            doc,
            layout,
            &resolved,
            to_id("contained-child"),
            None,
            None,
            0.5
        ),
        Some(ActorClipResolution::Unclipped)
    );

    // Corner-only cropped one-sided clip smoothly un-rounds 24 -> 0 (r=12 at p=0.5).
    assert_eq!(
        resolve_actor_clips_for_test(
            doc,
            layout,
            &resolved,
            to_id("corner-cropped"),
            None,
            None,
            0.5
        ),
        Some(ActorClipResolution::Clips(vec![(
            [10.0, 110.0, 80.0, 80.0],
            12.0
        )]))
    );

    // Opposing unpaired cropping clips pair 1:1 into ONE interpolated clip (120->200 => x=160, 60->80 => 70, r=16->8 => 12).
    assert_eq!(
        resolve_actor_clips_for_test(
            doc,
            layout,
            &resolved,
            to_id("opposing-child"),
            None,
            None,
            0.5
        ),
        Some(ActorClipResolution::Clips(vec![(
            [160.0, 110.0, 70.0, 70.0],
            12.0
        )]))
    );
}

#[test]
fn morph_pair_overrides_scenario_2_upfront_validation_all_progress() {
    use crate::compiler::emit::frame::{TransitionKind, TransitionSpec};

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": { "type": "box", "id": "a", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#dc2626" } }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 70.0 },
                            "node": { "type": "box", "id": "only-from", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#2563eb" } }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "size": { "width": 240.0, "height": 120.0 },
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": { "type": "box", "id": "a", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#dc2626" } }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 70.0 },
                            "node": { "type": "box", "id": "only-to", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#16a34a" } }
                        }
                    ]
                }
            }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 240,
                height: 120,
            },
        })
        .unwrap();
    let p1 = PageSelector::Id("p1".to_owned());
    let p2 = PageSelector::Id("p2".to_owned());

    let bad_kinds: Vec<(&str, TransitionKind)> = vec![
        (
            "empty exclude",
            TransitionKind::Morph {
                exclude: vec![String::new()],
                pairs: Vec::new(),
            },
        ),
        (
            "whitespace exclude",
            TransitionKind::Morph {
                exclude: vec!["   ".to_owned()],
                pairs: Vec::new(),
            },
        ),
        (
            "control char exclude",
            TransitionKind::Morph {
                exclude: vec!["a\t".to_owned()],
                pairs: Vec::new(),
            },
        ),
        (
            "duplicate exclude",
            TransitionKind::Morph {
                exclude: vec!["a".to_owned(), "a".to_owned()],
                pairs: Vec::new(),
            },
        ),
        (
            "empty pair.from",
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: vec![MorphPair {
                    from: String::new(),
                    to: "a".to_owned(),
                }],
            },
        ),
        (
            "whitespace pair.to",
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: vec![MorphPair {
                    from: "a".to_owned(),
                    to: " \n ".to_owned(),
                }],
            },
        ),
        (
            "control char pair.to",
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: vec![MorphPair {
                    from: "a".to_owned(),
                    to: "only-to\x07".to_owned(),
                }],
            },
        ),
        (
            "duplicate pair.from",
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: vec![
                    MorphPair {
                        from: "a".to_owned(),
                        to: "a".to_owned(),
                    },
                    MorphPair {
                        from: "a".to_owned(),
                        to: "only-to".to_owned(),
                    },
                ],
            },
        ),
        (
            "duplicate pair.to",
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: vec![
                    MorphPair {
                        from: "a".to_owned(),
                        to: "only-to".to_owned(),
                    },
                    MorphPair {
                        from: "only-from".to_owned(),
                        to: "only-to".to_owned(),
                    },
                ],
            },
        ),
        (
            "exclude intersects pair.from",
            TransitionKind::Morph {
                exclude: vec!["a".to_owned()],
                pairs: vec![MorphPair {
                    from: "a".to_owned(),
                    to: "only-to".to_owned(),
                }],
            },
        ),
        (
            "exclude intersects pair.to",
            TransitionKind::Morph {
                exclude: vec!["only-to".to_owned()],
                pairs: vec![MorphPair {
                    from: "a".to_owned(),
                    to: "only-to".to_owned(),
                }],
            },
        ),
        (
            "pair.from missing on from_page",
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: vec![MorphPair {
                    from: "only-to".to_owned(),
                    to: "a".to_owned(),
                }],
            },
        ),
        (
            "pair.to missing on to_page",
            TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: vec![MorphPair {
                    from: "a".to_owned(),
                    to: "only-from".to_owned(),
                }],
            },
        ),
        (
            "exclude missing on both pages",
            TransitionKind::Morph {
                exclude: vec!["does-not-exist".to_owned()],
                pairs: Vec::new(),
            },
        ),
    ];

    for (label, kind) in &bad_kinds {
        for progress in [0.0_f32, 0.5_f32, 1.0_f32] {
            let tr = TransitionSpec {
                kind: kind.clone(),
                progress,
                from_state: None,
                to_state: None,
            };
            let err_frame = sess.render_transition(&p1, &p2, &tr).expect_err(&format!(
                "{label} at p={progress} render_transition must fail"
            ));
            assert_eq!(
                err_frame.code(),
                ErrorCode::InvalidFrameState,
                "{label} at p={progress}: {err_frame}"
            );
            let err_png = sess
                .render_transition_png(&p1, &p2, &tr)
                .expect_err(&format!(
                    "{label} at p={progress} render_transition_png must fail"
                ));
            assert_eq!(
                err_png.code(),
                ErrorCode::InvalidFrameState,
                "{label} at p={progress}: {err_png}"
            );
        }
    }
    assert_eq!(
        sess.morph_topology_cache_len(),
        0,
        "failed validations must never populate morph_topologies cache"
    );

    // Upfront override validation also runs BEFORE mismatched-size Scale RASTER_EMIT_FAILED.
    let mut scale_sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let err_before_size = scale_sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: vec!["missing".to_owned()],
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap_err();
    assert_eq!(err_before_size.code(), ErrorCode::InvalidFrameState);
}

#[test]
fn morph_pair_overrides_scenario_3_precedence_preemption_swaps_self_pairs_and_fade_fallback() {
    use super::morph::{
        MorphActorMode, MorphPairOrigin, MorphTopology, resolve_morph_frame_for_test,
    };
    use crate::compiler::emit::frame::{TransitionKind, TransitionSpec};

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let box_at = |id: &str, left: f64, top: f64, color: &str| {
        json!({
            "inset": { "top": top, "right": 0.0, "bottom": 0.0, "left": left },
            "node": {
                "type": "box",
                "id": id,
                "width": 40.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": color }
            }
        })
    };
    let spec = json!({
        "defaultPageSize": { "width": 240.0, "height": 120.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        box_at("a", 10.0, 10.0, "#dc2626"),
                        box_at("b", 180.0, 10.0, "#2563eb"),
                        box_at("c", 10.0, 70.0, "#16a34a")
                    ]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        box_at("a", 10.0, 10.0, "#dc2626"),
                        box_at("b", 180.0, 10.0, "#2563eb"),
                        box_at("c", 180.0, 70.0, "#16a34a")
                    ]
                }
            },
            {
                "type": "page",
                "id": "p3",
                "size": { "width": 300.0, "height": 120.0 },
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        box_at("wide-target", 220.0, 10.0, "#2563eb")
                    ]
                }
            }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let doc = compiled.doc();
    let layout = compiled.layout();
    let from_id = |name: &str| doc.pages[0].node_by_element_id[name];
    let to_id = |name: &str| doc.pages[1].node_by_element_id[name];

    // 1. Preemption: pairs: [{ from: "a", to: "b" }] without exclude yields strictly (a->b ExplicitPair) + (c->c ExplicitId).
    let ov_preempt = validate_morph_overrides(
        doc,
        0,
        1,
        &[],
        &[MorphPair {
            from: "a".to_owned(),
            to: "b".to_owned(),
        }],
    )
    .unwrap();
    let topo_preempt = MorphTopology::build(doc, 0, 1, &ov_preempt);
    assert_eq!(topo_preempt.pairs.len(), 2);
    assert!(
        topo_preempt
            .pairs
            .iter()
            .any(|p| p.from_node == from_id("a")
                && p.to_node == to_id("b")
                && p.origin == MorphPairOrigin::ExplicitPair)
    );
    assert!(
        topo_preempt
            .pairs
            .iter()
            .any(|p| p.from_node == from_id("c")
                && p.to_node == to_id("c")
                && p.origin == MorphPairOrigin::ExplicitId)
    );
    assert!(!topo_preempt.from_matched.contains(&from_id("b")));
    assert!(!topo_preempt.to_matched.contains(&to_id("a")));
    let resolved_preempt =
        resolve_morph_frame_for_test(doc, layout, &topo_preempt, 0, 1, None, None).unwrap();
    assert_eq!(
        resolved_preempt.actors_by_to_node[&to_id("b")].mode,
        MorphActorMode::VectorBox
    );

    // 1b. Differing-size Canvas pages pair via ExplicitPair using ViewTransition fallback cleanly.
    let ov_diff = validate_morph_overrides(
        doc,
        0,
        2,
        &[],
        &[MorphPair {
            from: "a".to_owned(),
            to: "wide-target".to_owned(),
        }],
    )
    .unwrap();
    let topo_diff = MorphTopology::build(doc, 0, 2, &ov_diff);
    assert_eq!(topo_diff.pairs.len(), 1);
    assert_eq!(topo_diff.pairs[0].origin, MorphPairOrigin::ExplicitPair);
    let resolved_diff =
        resolve_morph_frame_for_test(doc, layout, &topo_diff, 0, 2, None, None).unwrap();
    let wide_target_id = doc.pages[2].node_by_element_id["wide-target"];
    assert_eq!(
        resolved_diff.actors_by_to_node[&wide_target_id].mode,
        MorphActorMode::ViewTransition
    );
    let mut canvas_sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 300,
                height: 120,
            },
        })
        .unwrap();
    let diff_mid = canvas_sess
        .render_transition(
            &PageSelector::Id("p1".to_owned()),
            &PageSelector::Id("p3".to_owned()),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: vec![MorphPair {
                        from: "a".to_owned(),
                        to: "wide-target".to_owned(),
                    }],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let diff_fade = canvas_sess
        .render_transition(
            &PageSelector::Id("p1".to_owned()),
            &PageSelector::Id("p3".to_owned()),
            &TransitionSpec {
                kind: TransitionKind::Fade {},
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_ne!(
        diff_mid.pixels(),
        diff_fade.pixels(),
        "differing-size explicit pair should morph via ViewTransition rather than plain Fade"
    );

    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let p1 = PageSelector::Id("p1".to_owned());
    let p2 = PageSelector::Id("p2".to_owned());

    // At p=0.5, `a` (x=10) -> `b` (x=180) lands midway at x=95..135 with blended purple color!
    let preempt_mid = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: vec![MorphPair {
                        from: "a".to_owned(),
                        to: "b".to_owned(),
                    }],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let mid_px = {
        let idx = (30 * preempt_mid.width() + 115) as usize * 4;
        [
            preempt_mid.pixels()[idx],
            preempt_mid.pixels()[idx + 1],
            preempt_mid.pixels()[idx + 2],
            preempt_mid.pixels()[idx + 3],
        ]
    };
    assert!(
        mid_px[0] > 100 && mid_px[2] > 100 && mid_px[1] < 100,
        "a->b midpoint at (115,30) should blend red+blue to purple, got {mid_px:?}"
    );

    // 2. Symmetric swap pairs both boxes cleanly.
    let ov_swap = validate_morph_overrides(
        doc,
        0,
        1,
        &["c".to_owned()],
        &[
            MorphPair {
                from: "a".to_owned(),
                to: "b".to_owned(),
            },
            MorphPair {
                from: "b".to_owned(),
                to: "a".to_owned(),
            },
        ],
    )
    .unwrap();
    let topo_swap = MorphTopology::build(doc, 0, 1, &ov_swap);
    assert_eq!(topo_swap.pairs.len(), 2);
    assert!(
        topo_swap
            .pairs
            .iter()
            .all(|p| p.origin == MorphPairOrigin::ExplicitPair)
    );

    // 3. Idempotent self-pair renders byte-identically to plain morph.
    let ov_self = validate_morph_overrides(
        doc,
        0,
        1,
        &[],
        &[MorphPair {
            from: "a".to_owned(),
            to: "a".to_owned(),
        }],
    )
    .unwrap();
    let topo_self = MorphTopology::build(doc, 0, 1, &ov_self);
    assert!(topo_self.pairs.iter().any(|p| p.from_node == from_id("a")
        && p.to_node == to_id("a")
        && p.origin == MorphPairOrigin::ExplicitPair));
    let plain_mid = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let self_mid = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: vec![MorphPair {
                        from: "a".to_owned(),
                        to: "a".to_owned(),
                    }],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(
        self_mid.pixels(),
        plain_mid.pixels(),
        "idempotent self-pair must render byte-identically to plain morph"
    );

    // 4. Excluding all shared IDs delegates unconditionally to Fade (byte-identical at p=0.5).
    let fade_mid = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Fade {},
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let all_excluded_mid = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(
        all_excluded_mid.pixels(),
        fade_mid.pixels(),
        "excluding all shared IDs must delegate byte-identically to Fade"
    );
}

#[test]
fn morph_pair_overrides_scenario_5_node_only_container_exclusion() {
    use super::morph::{
        ActorClipResolution, MorphActorMode, MorphPairOrigin, MorphTopology,
        resolve_actor_clips_for_test, resolve_morph_frame_for_test,
    };
    use crate::compiler::emit::frame::{TransitionKind, TransitionSpec};

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let make_page = |page_id: &str, card_left: f64, badge_left: f64, card_color: &str| {
        json!({
            "type": "page",
            "id": page_id,
            "fill": { "type": "solid", "color": "#ffffff" },
            "root": {
                "type": "layer",
                "children": [
                    {
                        "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": card_left },
                        "node": {
                            "type": "box",
                            "id": "card",
                            "width": 60.0,
                            "height": 40.0,
                            "radius": 12.0,
                            "clip": true,
                            "fill": { "type": "solid", "color": card_color },
                            "child": {
                                "type": "text",
                                "id": "title",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Hello World Long Title" }]
                            }
                        }
                    },
                    {
                        "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                        "node": {
                            "type": "box",
                            "width": 220.0,
                            "height": 60.0,
                            "child": {
                                "type": "diagram",
                                "id": "diag",
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        {
                                            "inset": { "top": 5.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                                            "node": {
                                                "type": "box",
                                                "anchor": "inner-a",
                                                "width": 40.0,
                                                "height": 20.0,
                                                "fill": { "type": "solid", "color": "#2563eb" }
                                            }
                                        },
                                        {
                                            "inset": { "top": 5.0, "right": 0.0, "bottom": 0.0, "left": badge_left },
                                            "node": {
                                                "type": "box",
                                                "id": "badge",
                                                "width": 30.0,
                                                "height": 20.0,
                                                "fill": { "type": "solid", "color": "#16a34a" }
                                            }
                                        }
                                    ]
                                },
                                "connectors": []
                            }
                        }
                    }
                ]
            }
        })
    };

    let spec = json!({
        "defaultPageSize": { "width": 240.0, "height": 150.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [
            make_page("p1", 10.0, 70.0, "#fee2e2"),
            make_page("p2", 120.0, 170.0, "#dbeafe")
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let doc = compiled.doc();
    let layout = compiled.layout();
    let to_id = |name: &str| doc.pages[1].node_by_element_id[name];

    let ov =
        validate_morph_overrides(doc, 0, 1, &["card".to_owned(), "diag".to_owned()], &[]).unwrap();
    let topo = MorphTopology::build(doc, 0, 1, &ov);

    // Excluding `card` and `diag` keeps `title` and `badge` matched while dropping `card`, `diag`,
    // and `diag`'s Phase 2 unnamed anchor `inner-a`.
    assert_eq!(topo.pairs.len(), 2);
    assert!(
        topo.pairs
            .iter()
            .all(|p| p.origin == MorphPairOrigin::ExplicitId)
    );
    assert!(topo.to_matched.contains(&to_id("title")));
    assert!(topo.to_matched.contains(&to_id("badge")));
    assert!(!topo.to_matched.contains(&to_id("card")));
    assert!(!topo.to_matched.contains(&to_id("diag")));

    let resolved = resolve_morph_frame_for_test(doc, layout, &topo, 0, 1, None, None).unwrap();
    assert_eq!(
        resolved.actors_by_to_node[&to_id("badge")].mode,
        MorphActorMode::VectorBox
    );
    assert!(matches!(
        resolved.actors_by_to_node[&to_id("title")].mode,
        MorphActorMode::VectorTextDirect | MorphActorMode::VectorTextCrossFade
    ));

    // `title` still receives unpaired opposing clip continuity from excluded `card(clip: true)`.
    let clips =
        resolve_actor_clips_for_test(doc, layout, &resolved, to_id("title"), None, None, 0.5);
    assert!(
        matches!(clips, Some(ActorClipResolution::Clips(ref v)) if v.len() == 1),
        "title must inherit unpaired clip continuity from excluded card, got {clips:?}"
    );

    // Verify rendered midpoint moves `badge` cleanly midway between x=70+10=80 and x=170+10=180 => x=130..160.
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid = sess
        .render_transition(
            &PageSelector::Id("p1".to_owned()),
            &PageSelector::Id("p2".to_owned()),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: vec!["card".to_owned(), "diag".to_owned()],
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let idx = (85 * mid.width() + 145) as usize * 4;
    let badge_px = [
        mid.pixels()[idx],
        mid.pixels()[idx + 1],
        mid.pixels()[idx + 2],
        mid.pixels()[idx + 3],
    ];
    assert!(
        badge_px[1] > 140 && badge_px[0] < 40,
        "badge should morph cleanly at midpoint x=145, y=85 despite excluded diag, got {badge_px:?}"
    );
}

#[test]
fn morph_pair_overrides_scenario_6_same_page_asymmetric_ancestor_descendant_and_cross_boundary() {
    use crate::compiler::emit::frame::{TransitionKind, TransitionSpec};
    use crate::compiler::layout::{LaidOutConnector, LaidOutNodeKind};

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let diagram_layer = json!({
        "inset": { "top": 95.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
        "node": {
            "type": "box",
            "width": 300.0,
            "height": 115.0,
            "child": {
                "type": "diagram",
                "id": "d",
                "child": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 8.0, "right": 0.0, "bottom": 0.0, "left": 8.0 },
                            "node": {
                                "type": "box",
                                "id": "da",
                                "anchor": "da",
                                "width": 40.0,
                                "height": 24.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        },
                        {
                            "inset": { "top": 8.0, "right": 0.0, "bottom": 0.0, "left": 240.0 },
                            "node": {
                                "type": "box",
                                "id": "db",
                                "anchor": "db",
                                "width": 40.0,
                                "height": 24.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        },
                        {
                            "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 8.0 },
                            "node": {
                                "type": "box",
                                "width": 40.0,
                                "height": 24.0,
                                "fill": { "type": "solid", "color": "#16a34a" }
                            }
                        }
                    ]
                },
                "connectors": [{
                    "type": "edge",
                    "from": { "anchor": "da", "side": "right" },
                    "to": { "anchor": "db", "side": "left" },
                    "route": { "type": "straight" },
                    "stroke": { "weight": 2.0, "color": "#111827" },
                    "labels": [
                        {
                            "at": 0.2,
                            "offset": { "x": 0.0, "y": 16.0 },
                            "node": {
                                "type": "box",
                                "id": "la",
                                "width": 24.0,
                                "height": 14.0,
                                "fill": { "type": "solid", "color": "#f97316" }
                            }
                        },
                        {
                            "at": 0.5,
                            "offset": { "x": 0.0, "y": 16.0 },
                            "node": {
                                "type": "box",
                                "id": "lb",
                                "width": 24.0,
                                "height": 14.0,
                                "fill": { "type": "solid", "color": "#06b6d4" }
                            }
                        },
                        {
                            "at": 0.8,
                            "offset": { "x": 0.0, "y": 16.0 },
                            "node": {
                                "type": "box",
                                "width": 24.0,
                                "height": 14.0,
                                "fill": { "type": "solid", "color": "#10b981" }
                            }
                        }
                    ]
                }]
            }
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 220.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 9.0, "weight": 400, "leading": 12.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "fill": { "type": "solid", "color": "#ffffff" },
            "root": {
                "type": "layer",
                "children": [
                    // Static chrome unnamed green bar at top (y=6..20, x=10..310).
                    {
                        "inset": { "top": 6.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                        "node": {
                            "type": "box",
                            "width": 300.0,
                            "height": 14.0,
                            "fill": { "type": "solid", "color": "#16a34a" }
                        }
                    },
                    // Top-level boxes `a` (red, x=10..50, y=30..60) and `b` (blue, x=120..160, y=30..60).
                    {
                        "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                        "node": {
                            "type": "box",
                            "id": "a",
                            "width": 40.0,
                            "height": 30.0,
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    },
                    {
                        "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 120.0 },
                        "node": {
                            "type": "box",
                            "id": "b",
                            "width": 40.0,
                            "height": 30.0,
                            "fill": { "type": "solid", "color": "#2563eb" }
                        }
                    },
                    // Nested outer(clip:true) (yellow, x=200..300, y=30..80) wrapping inner (purple, x=220..260, y=45..65).
                    {
                        "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
                        "node": {
                            "type": "box",
                            "id": "outer",
                            "width": 100.0,
                            "height": 50.0,
                            "clip": true,
                            "padding": { "top": 15.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "fill": { "type": "solid", "color": "#eab308" },
                            "child": {
                                "type": "box",
                                "id": "inner",
                                "width": 40.0,
                                "height": 20.0,
                                "fill": { "type": "solid", "color": "#9333ea" }
                            }
                        }
                    },
                    diagram_layer
                ]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let p1 = PageSelector::Id("p1".to_owned());
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };
    let pixel = |frame: &crate::compiler::emit::RasterFrame, x: u32, y: u32| -> [u8; 4] {
        let idx = (y * frame.width() + x) as usize * 4;
        [
            frame.pixels()[idx],
            frame.pixels()[idx + 1],
            frame.pixels()[idx + 2],
            frame.pixels()[idx + 3],
        ]
    };

    let mut base_sess = compiled.raster_session(&opts).unwrap();
    let resting = base_sess.render_frame(&p1, None).unwrap();
    let hdr_rest = pixel(&resting, 150, 12);
    let ds_rest = pixel(&resting, 30, 187);
    let a_rest = pixel(&resting, 30, 45);
    let b_rest = pixel(&resting, 140, 45);
    let outer_edge_rest = pixel(&resting, 205, 35);
    let da_rest = pixel(&resting, 35, 115);
    let db_rest = pixel(&resting, 270, 115);

    // Find exact pixel center of unnamed static label `lc` from diagram layout.
    let doc = compiled.doc();
    let layout = compiled.layout();
    let d_id = doc.pages[0].node_by_element_id["d"];
    let LaidOutNodeKind::Diagram(ld) = &layout.node(d_id).unwrap().kind else {
        panic!("expected laid out diagram");
    };
    let LaidOutConnector::Edge { label_nodes, .. } = &ld.connectors[0] else {
        panic!("expected edge connector");
    };
    let la_rect = layout.node(label_nodes[0]).unwrap().rect;
    let lb_rect = layout.node(label_nodes[1]).unwrap().rect;
    let lc_rect = layout.node(label_nodes[2]).unwrap().rect;
    let center_of = |r: Rect| -> (u32, u32) {
        (
            (r.x().get() + r.width().get() * 0.5).round() as u32,
            (r.y().get() + r.height().get() * 0.5).round() as u32,
        )
    };
    let (la_cx, la_cy) = center_of(la_rect);
    let (lb_cx, lb_cy) = center_of(lb_rect);
    let (lc_cx, lc_cy) = center_of(lc_rect);
    let lc_rest = pixel(&resting, lc_cx, lc_cy);
    let la_rest = pixel(&resting, la_cx, la_cy);
    let lb_rest = pixel(&resting, lb_cx, lb_cy);

    let run_case = |pairs: Vec<MorphPair>, expect_zero_full_scratch: bool| {
        let mut sess = compiled.raster_session(&opts).unwrap();
        let make_tr = |progress: f32| TransitionSpec {
            kind: TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: pairs.clone(),
            },
            progress,
            from_state: None,
            to_state: None,
        };
        let f0 = sess.render_transition(&p1, &p1, &make_tr(0.0)).unwrap();
        let f1 = sess.render_transition(&p1, &p1, &make_tr(1.0)).unwrap();
        assert_eq!(f0.pixels(), resting.pixels(), "p=0.0 must be byte-exact");
        assert_eq!(f1.pixels(), resting.pixels(), "p=1.0 must be byte-exact");

        let mid = sess.render_transition(&p1, &p1, &make_tr(0.5)).unwrap();
        if expect_zero_full_scratch {
            assert_eq!(
                sess.transition_scratch_allocated(),
                (false, false),
                "expected zero full-canvas transition scratch allocation for pairs={pairs:?}"
            );
        }
        assert_eq!(
            pixel(&mid, 150, 12),
            hdr_rest,
            "static chrome hdr must stay blink-free for pairs={pairs:?}"
        );
        assert_eq!(
            pixel(&mid, 30, 187),
            ds_rest,
            "static diagram sibling ds must stay blink-free for pairs={pairs:?}"
        );
        assert_eq!(
            pixel(&mid, lc_cx, lc_cy),
            lc_rest,
            "static diagram label lc must stay blink-free for pairs={pairs:?}"
        );
        mid
    };

    // 1. Top-level asymmetric `a -> b`: unmatched `a` fades 0->1 (blended with white, != full red),
    //    unmatched `b` fades 1->0 (blended with white, != full blue).
    let mid_ab = run_case(
        vec![MorphPair {
            from: "a".to_owned(),
            to: "b".to_owned(),
        }],
        false,
    );
    let a_at_mid = pixel(&mid_ab, 30, 45);
    let b_at_mid = pixel(&mid_ab, 140, 45);
    assert_ne!(
        a_at_mid, a_rest,
        "unmatched entering a must fade (~50%), not paint opaque 1.0"
    );
    assert!(
        a_at_mid[0] > 200 && a_at_mid[1] > 100,
        "entering a should be ~50% red over white, got {a_at_mid:?}"
    );
    assert_ne!(
        b_at_mid, b_rest,
        "unmatched exiting b must fade (~50%), not paint opaque 1.0"
    );
    assert!(
        b_at_mid[2] > 200 && b_at_mid[0] > 100,
        "exiting b should be ~50% blue over white, got {b_at_mid:?}"
    );

    // 2. Top-level symmetric swap `a <-> b`: zero full-canvas transition scratch allocation!
    let _mid_swap = run_case(
        vec![
            MorphPair {
                from: "a".to_owned(),
                to: "b".to_owned(),
            },
            MorphPair {
                from: "b".to_owned(),
                to: "a".to_owned(),
            },
        ],
        true,
    );

    // 3. Ancestor-descendant `outer -> inner` and reverse `inner -> outer`.
    let mid_oi = run_case(
        vec![MorphPair {
            from: "outer".to_owned(),
            to: "inner".to_owned(),
        }],
        false,
    );
    assert_ne!(
        pixel(&mid_oi, 205, 35),
        outer_edge_rest,
        "outer->inner unmatched outer corner must fade, not double-paint opaque 1.0"
    );
    let mid_io = run_case(
        vec![MorphPair {
            from: "inner".to_owned(),
            to: "outer".to_owned(),
        }],
        false,
    );
    assert_ne!(
        pixel(&mid_io, 205, 35),
        outer_edge_rest,
        "inner->outer unmatched outer corner must fade, not double-paint opaque 1.0"
    );

    // 4. Inside diagram `d`: asymmetric `da -> db` and `la -> lb` stay zero full-canvas scratch!
    let mid_dadb = run_case(
        vec![MorphPair {
            from: "da".to_owned(),
            to: "db".to_owned(),
        }],
        true,
    );
    assert_ne!(
        pixel(&mid_dadb, 35, 115),
        da_rest,
        "unmatched entering da inside d must fade (~50%), not paint opaque 1.0"
    );
    assert_ne!(
        pixel(&mid_dadb, 270, 115),
        db_rest,
        "unmatched exiting db inside d must fade (~50%), not paint opaque 1.0"
    );

    let mid_lalb = run_case(
        vec![MorphPair {
            from: "la".to_owned(),
            to: "lb".to_owned(),
        }],
        true,
    );
    assert_ne!(
        pixel(&mid_lalb, la_cx, la_cy),
        la_rest,
        "unmatched entering la inside d must fade (~50%), not paint opaque 1.0"
    );
    assert_ne!(
        pixel(&mid_lalb, lb_cx, lb_cy),
        lb_rest,
        "unmatched exiting lb inside d must fade (~50%), not paint opaque 1.0"
    );

    // 5. Cross-boundary `da -> a` and `a -> la`.
    let mid_da_a = run_case(
        vec![MorphPair {
            from: "da".to_owned(),
            to: "a".to_owned(),
        }],
        false,
    );
    assert_ne!(
        pixel(&mid_da_a, 35, 115),
        da_rest,
        "cross-boundary da->a entering da must fade cleanly"
    );
    assert_ne!(
        pixel(&mid_da_a, 30, 45),
        a_rest,
        "cross-boundary da->a exiting a must fade cleanly"
    );

    let mid_a_la = run_case(
        vec![MorphPair {
            from: "a".to_owned(),
            to: "la".to_owned(),
        }],
        false,
    );
    assert_ne!(
        pixel(&mid_a_la, 30, 45),
        a_rest,
        "cross-boundary a->la entering a must fade cleanly"
    );
    assert_ne!(
        pixel(&mid_a_la, la_cx, la_cy),
        la_rest,
        "cross-boundary a->la exiting la must fade cleanly"
    );
}

#[test]
fn morph_pair_overrides_scenario_7_canonical_cache_hit_isolation_boundary_and_fifo_cap() {
    use crate::compiler::emit::frame::{TransitionKind, TransitionSpec};

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let make_children = |shift: f64| -> Vec<Value> {
        (0..9)
            .map(|i| {
                json!({
                    "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 5.0 + (i as f64) * 20.0 + shift },
                    "node": {
                        "type": "box",
                        "id": format!("n{i}"),
                        "width": 16.0,
                        "height": 16.0,
                        "fill": { "type": "solid", "color": if i % 2 == 0 { "#dc2626" } else { "#2563eb" } }
                    }
                })
            })
            .collect()
    };
    let spec = json!({
        "defaultPageSize": { "width": 220.0, "height": 60.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111827" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "p1", "fill": { "type": "solid", "color": "#ffffff" }, "root": { "type": "layer", "children": make_children(0.0) } },
            { "type": "page", "id": "p2", "fill": { "type": "solid", "color": "#ffffff" }, "root": { "type": "layer", "children": make_children(12.0) } }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let p1 = PageSelector::Id("p1".to_owned());
    let p2 = PageSelector::Id("p2".to_owned());

    // 1. Boundary progress (0.0 and 1.0) never pollutes morph_topologies cache.
    for progress in [0.0_f32, 1.0_f32] {
        let _ = sess
            .render_transition(
                &p1,
                &p2,
                &TransitionSpec {
                    kind: TransitionKind::Morph {
                        exclude: vec!["n0".to_owned()],
                        pairs: Vec::new(),
                    },
                    progress,
                    from_state: None,
                    to_state: None,
                },
            )
            .unwrap();
    }
    assert_eq!(sess.morph_topology_cache_len(), 0);

    // 2. Permuted exclude order hits same canonical cache entry and produces byte-identical frames.
    let f_ex_1 = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: vec!["n0".to_owned(), "n1".to_owned()],
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(sess.morph_topology_cache_len(), 1);
    let f_ex_2 = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: vec!["n1".to_owned(), "n0".to_owned()],
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(sess.morph_topology_cache_len(), 1);
    assert_eq!(f_ex_1.pixels(), f_ex_2.pixels());

    // 3. Permuted pairs order hits same canonical cache entry and produces byte-identical frames.
    let f_pr_1 = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: vec![
                        MorphPair {
                            from: "n2".to_owned(),
                            to: "n3".to_owned(),
                        },
                        MorphPair {
                            from: "n4".to_owned(),
                            to: "n5".to_owned(),
                        },
                    ],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(sess.morph_topology_cache_len(), 2);
    let f_pr_2 = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: vec![
                        MorphPair {
                            from: "n4".to_owned(),
                            to: "n5".to_owned(),
                        },
                        MorphPair {
                            from: "n2".to_owned(),
                            to: "n3".to_owned(),
                        },
                    ],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(sess.morph_topology_cache_len(), 2);
    assert_eq!(f_pr_1.pixels(), f_pr_2.pixels());

    // 4. Distinct override set creates distinct cache entry and renders distinct pixels (no stale reuse).
    let f_distinct = sess
        .render_transition(
            &p1,
            &p2,
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: vec!["n0".to_owned()],
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(sess.morph_topology_cache_len(), 3);
    assert_ne!(f_distinct.pixels(), f_ex_1.pixels());

    // 5. FIFO cap bounds cache strictly at 256 entries across 265 distinct keys.
    for mask in 1_u32..=265 {
        let mut exclude = Vec::new();
        for bit in 0..9_u32 {
            if (mask & (1 << bit)) != 0 {
                exclude.push(format!("n{bit}"));
            }
        }
        let _ = sess
            .render_transition(
                &p1,
                &p2,
                &TransitionSpec {
                    kind: TransitionKind::Morph {
                        exclude,
                        pairs: Vec::new(),
                    },
                    progress: 0.5,
                    from_state: None,
                    to_state: None,
                },
            )
            .unwrap();
        assert!(sess.morph_topology_cache_len() <= 256);
    }
    assert_eq!(sess.morph_topology_cache_len(), 256);
}

#[test]
fn render_offscreen_crossfade_f64_weight_parity_across_both_and_single_side_modes() {
    // Witness where `round(p64 * 256.0) == 0` in `f64` while `round((p64 as f32) * 256.0) == 1`.
    let p64: f64 = 1.0 / 512.0 - 1e-11;
    assert_eq!((p64 * 256.0).round() as u32, 0);
    assert_eq!(((p64 as f32) * 256.0).round() as u32, 1);
    assert_eq!(crossfade_weights_u32(p64), (256, 0));

    let p64_hi: f64 = 1.0 - p64;
    assert_eq!((p64_hi * 256.0).round() as u32, 256);
    assert_eq!(crossfade_weights_u32(p64_hi), (0, 256));

    for sample in [0.0_f64, p64, 0.25, 0.5, 0.75, p64_hi, 1.0] {
        let (w_a, w_b) = crossfade_weights_u32(sample);
        assert_eq!(w_a + w_b, 256, "weights must sum to 256 at sample={sample}");
    }

    let run_mode = |sides: CrossfadeSides, weight: f64| -> [u8; 4] {
        let mut dst = Pixmap::new(4, 4).unwrap();
        let mut pool = MaskPool::new();
        let mut target = RenderTarget::new(&mut dst, &mut pool, 1.0, 0.0, 0.0);
        render_offscreen_crossfade(
            &mut target,
            OffscreenCrossfadeSpec {
                rect: (0, 0, 4, 4),
                sides,
                weight,
                label: "parity test",
            },
            |side, pm, _pool| {
                match side {
                    CrossfadeSide::From => pm.fill(Color::from_rgba8(255, 0, 0, 255)),
                    CrossfadeSide::To => pm.fill(Color::from_rgba8(0, 0, 255, 255)),
                }
                Ok(())
            },
        )
        .unwrap();
        target.finish();
        pixmap_px(&dst, 2, 2)
    };

    // At `p64`: `(w_a, w_b) == (256, 0)` across all three modes (zero 1/256 blue channel bleed!).
    let both_lo = run_mode(CrossfadeSides::Both, p64);
    let from_lo = run_mode(CrossfadeSides::FromOnly, p64);
    let to_lo = run_mode(CrossfadeSides::ToOnly, p64);
    assert_eq!(both_lo, [255, 0, 0, 255]);
    assert_eq!(from_lo, [255, 0, 0, 255]);
    assert_eq!(to_lo, [0, 0, 0, 0]);
    assert_eq!(both_lo, from_lo);

    // At `1.0 - p64`: `(w_a, w_b) == (0, 256)` across all three modes (zero 1/256 red channel bleed!).
    let both_hi = run_mode(CrossfadeSides::Both, p64_hi);
    let from_hi = run_mode(CrossfadeSides::FromOnly, p64_hi);
    let to_hi = run_mode(CrossfadeSides::ToOnly, p64_hi);
    assert_eq!(both_hi, [0, 0, 255, 255]);
    assert_eq!(to_hi, [0, 0, 255, 255]);
    assert_eq!(from_hi, [0, 0, 0, 0]);
    assert_eq!(both_hi, to_hi);

    // At `0.5`: zero midpoint alpha dip (`a == 255`) and exact `(128, 0, 128, 255)` blend.
    assert_eq!(run_mode(CrossfadeSides::Both, 0.5), [128, 0, 128, 255]);
}
