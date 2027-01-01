//! Layer 3 PPTX image & media emitter: document-wide `MediaRegistry`, raster passthrough/transcoding,
//! EXIF pixel normalization, hermetic SVG rasterization, and `<p:pic>` DrawingML emission.

use std::borrow::Cow;

use indexmap::IndexMap;

use crate::compiler::bind::{BoundDocument, BoundImage, BoundImageAsset, ImageAssetId};
use crate::compiler::emit::common::clamp_radius;
use crate::compiler::emit::pptx::context::SlideContext;
use crate::compiler::emit::pptx::style::{
    write_no_ln, write_rect_or_round_rect_geom, write_rect_xfrm,
};
use crate::compiler::emit::pptx::units::{FULL_PCT_100K, ThousandthsPct};
use crate::compiler::emit::pptx::xml::XmlWriter;
use crate::compiler::emit::pptx::zip::ZipCompression;
#[cfg(feature = "svg")]
use crate::compiler::emit::svg_raster::render_static_svg_tree;
#[cfg(feature = "svg")]
use crate::error::EmitTarget;
use crate::error::F10Error;
use crate::geometry::Rect;
use crate::id::NodeId;
use crate::images::{
    DecodedImagePayload, DecodedPixelFormat, DecodedRasterPixels, ExifOrientation, ImageFormat,
    decode_jpeg_pixels, decode_webp_pixels,
};
#[cfg(feature = "svg")]
use crate::images::{extract_plain_svg_bytes, svg_requires_raster_fallback};
use crate::spec::ImageFit;

const SVG_BLIP_EXT_URI: &str = "{96DAC541-7B7A-43D3-8B79-37D633B846F1}";
const XMLNS_ASVG: &str = "http://schemas.microsoft.com/office/drawing/2016/SVG/main";

#[cfg(feature = "svg")]
const SVG_FALLBACK_SCALE_PX_PER_PT: f64 = 2.0;
#[cfg(feature = "svg")]
const SVG_FALLBACK_MAX_EDGE_PX: u32 = 2048;

/// Materialized `ppt/media/*` archive payload produced after all slides have been emitted.
pub(super) struct MediaPart<'a> {
    pub archive_path: String,
    pub bytes: Cow<'a, [u8]>,
    pub compression: ZipCompression,
}

/// Complete deduplicated media bundle and content-type extension flags for `[Content_Types].xml`.
pub(super) struct MaterializedMedia<'a> {
    pub parts: Vec<MediaPart<'a>>,
    pub has_png: bool,
    pub has_jpg: bool,
    pub has_svg: bool,
}

enum MediaSlotKind {
    PngPassthrough,
    JpegPassthrough,
    JpegTranscodePng,
    WebpTranscodePng,
    #[cfg(feature = "svg")]
    SvgVector {
        max_draw_w_pt: f64,
        max_draw_h_pt: f64,
    },
    #[cfg(feature = "svg")]
    SvgRasterOnly {
        max_draw_w_pt: f64,
        max_draw_h_pt: f64,
    },
}

struct MediaSlot {
    media_index: usize,
    kind: MediaSlotKind,
}

struct RegisteredMediaParts {
    primary_part_name: String,
    svg_part_name: Option<String>,
}

/// Two-phase document-wide media deduplication registry in deterministic first-emitted AST order.
///
/// Phase 1 (slide emission): `emit_image` registers only visible, positive-area images and tracks
/// the maximum `draw_rect` across all slides for each SVG asset.
/// Phase 2 (before ZIP assembly): `materialize` encodes/copies each slot once into `ppt/media/*`.
pub(super) struct MediaRegistry {
    slots: IndexMap<ImageAssetId, MediaSlot>,
}

impl MediaRegistry {
    pub(super) fn new() -> Self {
        Self {
            slots: IndexMap::new(),
        }
    }

    fn register(
        &mut self,
        asset_id: ImageAssetId,
        asset: &BoundImageAsset,
        draw_rect: Rect,
    ) -> Result<RegisteredMediaParts, F10Error> {
        #[cfg(feature = "svg")]
        let (draw_w, draw_h) = (
            f64::from(draw_rect.width().get()),
            f64::from(draw_rect.height().get()),
        );
        #[cfg(not(feature = "svg"))]
        let _ = draw_rect;

        if let Some(existing) = self.slots.get_mut(&asset_id) {
            match &mut existing.kind {
                MediaSlotKind::PngPassthrough
                | MediaSlotKind::JpegPassthrough
                | MediaSlotKind::JpegTranscodePng
                | MediaSlotKind::WebpTranscodePng => {}
                #[cfg(feature = "svg")]
                MediaSlotKind::SvgVector {
                    max_draw_w_pt,
                    max_draw_h_pt,
                }
                | MediaSlotKind::SvgRasterOnly {
                    max_draw_w_pt,
                    max_draw_h_pt,
                } => {
                    *max_draw_w_pt = max_draw_w_pt.max(draw_w);
                    *max_draw_h_pt = max_draw_h_pt.max(draw_h);
                }
            }
            return Ok(slot_part_names(existing));
        }

        let kind = match (asset.format, &asset.payload) {
            (ImageFormat::Png, DecodedImagePayload::Raster { .. }) => MediaSlotKind::PngPassthrough,
            (ImageFormat::Jpeg, DecodedImagePayload::Raster { orientation, .. }) => {
                if *orientation == ExifOrientation::Normal {
                    MediaSlotKind::JpegPassthrough
                } else {
                    MediaSlotKind::JpegTranscodePng
                }
            }
            (ImageFormat::Webp, DecodedImagePayload::Raster { .. }) => {
                MediaSlotKind::WebpTranscodePng
            }
            #[cfg(feature = "svg")]
            (ImageFormat::Svg, DecodedImagePayload::Svg { tree, .. }) => {
                if svg_requires_raster_fallback(tree) {
                    MediaSlotKind::SvgRasterOnly {
                        max_draw_w_pt: draw_w,
                        max_draw_h_pt: draw_h,
                    }
                } else {
                    MediaSlotKind::SvgVector {
                        max_draw_w_pt: draw_w,
                        max_draw_h_pt: draw_h,
                    }
                }
            }
            (ImageFormat::Svg, DecodedImagePayload::Raster { .. }) => {
                return Err(F10Error::PptxEmitFailed {
                    reason: format!(
                        "image asset `{}` has SVG format with non-SVG payload",
                        asset.key.as_str()
                    ),
                });
            }
            #[cfg(feature = "svg")]
            (
                ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Webp,
                DecodedImagePayload::Svg { .. },
            ) => {
                return Err(F10Error::PptxEmitFailed {
                    reason: format!(
                        "image asset `{}` has raster format {:?} with SVG payload",
                        asset.key.as_str(),
                        asset.format
                    ),
                });
            }
        };

        let media_index = self.slots.len() + 1;
        let slot = MediaSlot { media_index, kind };
        let names = slot_part_names(&slot);
        self.slots.insert(asset_id, slot);
        Ok(names)
    }

    /// Materializes every registered media slot in deterministic first-emitted AST order.
    pub(super) fn materialize<'a>(
        self,
        doc: &'a BoundDocument,
    ) -> Result<MaterializedMedia<'a>, F10Error> {
        let mut parts = Vec::with_capacity(self.slots.len());
        let mut has_png = false;
        let mut has_jpg = false;
        #[cfg(feature = "svg")]
        let mut has_svg = false;
        #[cfg(not(feature = "svg"))]
        let has_svg = false;

        for (asset_id, slot) in self.slots {
            let Some(asset) = doc.image(asset_id) else {
                return Err(F10Error::PptxEmitFailed {
                    reason: format!(
                        "missing bound image asset {} during PPTX media materialization",
                        asset_id.as_usize()
                    ),
                });
            };
            let idx = slot.media_index;
            match slot.kind {
                MediaSlotKind::PngPassthrough => {
                    parts.push(MediaPart {
                        archive_path: format!("ppt/media/image{idx}.png"),
                        bytes: Cow::Borrowed(asset.raw_bytes.as_ref()),
                        compression: ZipCompression::Store,
                    });
                    has_png = true;
                }
                MediaSlotKind::JpegPassthrough => {
                    parts.push(MediaPart {
                        archive_path: format!("ppt/media/image{idx}.jpg"),
                        bytes: Cow::Borrowed(asset.raw_bytes.as_ref()),
                        compression: ZipCompression::Store,
                    });
                    has_jpg = true;
                }
                MediaSlotKind::JpegTranscodePng => {
                    let decoded = decode_jpeg_pixels(asset.raw_bytes.as_ref()).map_err(|err| {
                        F10Error::PptxEmitFailed {
                            reason: format!(
                                "failed to decode JPEG asset `{}` for EXIF normalization: {err}",
                                asset.key.as_str()
                            ),
                        }
                    })?;
                    let (w, h, oriented_pixels) = apply_exif_orientation(&decoded)?;
                    let png_bytes = encode_png(w, h, decoded.format, &oriented_pixels)?;
                    parts.push(MediaPart {
                        archive_path: format!("ppt/media/image{idx}.png"),
                        bytes: Cow::Owned(png_bytes),
                        compression: ZipCompression::Store,
                    });
                    has_png = true;
                }
                MediaSlotKind::WebpTranscodePng => {
                    let decoded = decode_webp_pixels(asset.raw_bytes.as_ref()).map_err(|err| {
                        F10Error::PptxEmitFailed {
                            reason: format!(
                                "failed to decode WebP asset `{}` for PNG transcoding: {err}",
                                asset.key.as_str()
                            ),
                        }
                    })?;
                    let png_bytes = encode_png(
                        decoded.width,
                        decoded.height,
                        decoded.format,
                        &decoded.pixels,
                    )?;
                    parts.push(MediaPart {
                        archive_path: format!("ppt/media/image{idx}.png"),
                        bytes: Cow::Owned(png_bytes),
                        compression: ZipCompression::Store,
                    });
                    has_png = true;
                }
                #[cfg(feature = "svg")]
                MediaSlotKind::SvgVector {
                    max_draw_w_pt,
                    max_draw_h_pt,
                } => {
                    let tree = match &asset.payload {
                        DecodedImagePayload::Svg { tree, .. } => tree,
                        DecodedImagePayload::Raster { .. } => {
                            return Err(F10Error::PptxEmitFailed {
                                reason: format!(
                                    "SVG asset `{}` missing parsed tree during materialization",
                                    asset.key.as_str()
                                ),
                            });
                        }
                    };
                    let svg_bytes =
                        extract_plain_svg_bytes(asset.raw_bytes.as_ref()).map_err(|err| {
                            F10Error::PptxEmitFailed {
                                reason: format!(
                                    "failed to extract UTF-8 SVG bytes for `{}`: {err}",
                                    asset.key.as_str()
                                ),
                            }
                        })?;
                    let fallback_png = rasterize_svg_to_png(
                        tree,
                        asset.key.as_str(),
                        asset.natural_width,
                        asset.natural_height,
                        max_draw_w_pt,
                        max_draw_h_pt,
                    )?;
                    parts.push(MediaPart {
                        archive_path: format!("ppt/media/image{idx}.svg"),
                        bytes: svg_bytes,
                        compression: ZipCompression::Deflate,
                    });
                    parts.push(MediaPart {
                        archive_path: format!("ppt/media/image{idx}_fallback.png"),
                        bytes: Cow::Owned(fallback_png),
                        compression: ZipCompression::Store,
                    });
                    has_svg = true;
                    has_png = true;
                }
                #[cfg(feature = "svg")]
                MediaSlotKind::SvgRasterOnly {
                    max_draw_w_pt,
                    max_draw_h_pt,
                } => {
                    let tree = match &asset.payload {
                        DecodedImagePayload::Svg { tree, .. } => tree,
                        DecodedImagePayload::Raster { .. } => {
                            return Err(F10Error::PptxEmitFailed {
                                reason: format!(
                                    "SVG asset `{}` missing parsed tree during raster materialization",
                                    asset.key.as_str()
                                ),
                            });
                        }
                    };
                    let png_bytes = rasterize_svg_to_png(
                        tree,
                        asset.key.as_str(),
                        asset.natural_width,
                        asset.natural_height,
                        max_draw_w_pt,
                        max_draw_h_pt,
                    )?;
                    parts.push(MediaPart {
                        archive_path: format!("ppt/media/image{idx}.png"),
                        bytes: Cow::Owned(png_bytes),
                        compression: ZipCompression::Store,
                    });
                    has_png = true;
                }
            }
        }

        Ok(MaterializedMedia {
            parts,
            has_png,
            has_jpg,
            has_svg,
        })
    }
}

fn slot_part_names(slot: &MediaSlot) -> RegisteredMediaParts {
    let idx = slot.media_index;
    match slot.kind {
        MediaSlotKind::PngPassthrough
        | MediaSlotKind::JpegTranscodePng
        | MediaSlotKind::WebpTranscodePng => RegisteredMediaParts {
            primary_part_name: format!("image{idx}.png"),
            svg_part_name: None,
        },
        MediaSlotKind::JpegPassthrough => RegisteredMediaParts {
            primary_part_name: format!("image{idx}.jpg"),
            svg_part_name: None,
        },
        #[cfg(feature = "svg")]
        MediaSlotKind::SvgVector { .. } => RegisteredMediaParts {
            primary_part_name: format!("image{idx}_fallback.png"),
            svg_part_name: Some(format!("image{idx}.svg")),
        },
        #[cfg(feature = "svg")]
        MediaSlotKind::SvgRasterOnly { .. } => RegisteredMediaParts {
            primary_part_name: format!("image{idx}.png"),
            svg_part_name: None,
        },
    }
}

/// Request parameters for emitting a single `<p:pic>` node on the current slide.
pub(super) struct ImageEmitRequest<'a> {
    pub node_id: NodeId,
    pub bound_image: &'a BoundImage,
    pub rect: Rect,
    pub draw_rect: Rect,
    pub corner_radius: f32,
    pub inherited_opacity: f64,
}

/// Emits one `<p:pic>` element and registers its media part(s) in `MediaRegistry` and `SlideContext`.
///
/// Zero-area placements and invisible SVGs (`!has_visible_content`) are skipped cleanly without
/// emitting `<p:pic>` or allocating `ppt/media/*` slots.
pub(super) fn emit_image(
    w: &mut XmlWriter,
    doc: &BoundDocument,
    slide_ctx: &mut SlideContext,
    media: &mut MediaRegistry,
    req: ImageEmitRequest<'_>,
) -> Result<(), F10Error> {
    let Some(asset) = doc.image(req.bound_image.asset_id) else {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "missing bound image asset {} for node {}",
                req.bound_image.asset_id.as_usize(),
                req.node_id
            ),
        });
    };

    let rw = req.rect.width().get();
    let rh = req.rect.height().get();
    let dw = req.draw_rect.width().get();
    let dh = req.draw_rect.height().get();
    if rw <= 0.0 || rh <= 0.0 || dw <= 0.0 || dh <= 0.0 {
        return Ok(());
    }

    #[cfg(feature = "svg")]
    match &asset.payload {
        DecodedImagePayload::Svg {
            has_visible_content: false,
            ..
        } => return Ok(()),
        DecodedImagePayload::Svg {
            has_visible_content: true,
            ..
        }
        | DecodedImagePayload::Raster { .. } => {}
    }

    let registered = media.register(req.bound_image.asset_id, asset, req.draw_rect)?;
    let primary_rid = slide_ctx.register_media(&registered.primary_part_name)?;
    let svg_rid = match &registered.svg_part_name {
        Some(svg_part) => Some(slide_ctx.register_media(svg_part)?),
        None => None,
    };

    let (placement_rect, src_rect) = match req.bound_image.fit {
        ImageFit::Contain | ImageFit::Fill => (req.draw_rect, None),
        ImageFit::Cover => (req.rect, compute_cover_src_rect(req.rect, req.draw_rect)?),
    };

    let clamped_opacity = if req.inherited_opacity.is_finite() {
        req.inherited_opacity.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let opacity_pct = ThousandthsPct::from_unit_interval(clamped_opacity)?;
    let alpha_mod = (opacity_pct < ThousandthsPct::FULL).then_some(opacity_pct);

    let shape_id = slide_ctx.next_shape_id()?;
    let id_str = shape_id.to_string();
    let name = format!("Picture {shape_id}");
    let placement_w = placement_rect.width().get();
    let placement_h = placement_rect.height().get();
    let clamped_radius = clamp_radius(req.corner_radius, placement_w, placement_h);

    // Strict ECMA-376 XSD order on `<p:pic>`: `p:nvPicPr -> p:blipFill -> p:spPr`.
    w.elem("p:pic", &[], |w| {
        w.elem("p:nvPicPr", &[], |w| {
            w.empty(
                "p:cNvPr",
                &[("id", id_str.as_str()), ("name", name.as_str())],
            )?;
            w.elem("p:cNvPicPr", &[], |w| {
                w.empty("a:picLocks", &[("noChangeAspect", "1")])
            })?;
            w.empty("p:nvPr", &[])
        })?;
        // Strict ECMA-376 XSD order on `<p:blipFill>`: `a:blip -> a:srcRect -> a:stretch`.
        w.elem("p:blipFill", &[], |w| {
            write_blip(w, &primary_rid, alpha_mod, svg_rid.as_deref())?;
            if let Some(crop) = src_rect {
                let l = crop.l.to_string();
                let t = crop.t.to_string();
                let r = crop.r.to_string();
                let b = crop.b.to_string();
                w.empty(
                    "a:srcRect",
                    &[
                        ("l", l.as_str()),
                        ("t", t.as_str()),
                        ("r", r.as_str()),
                        ("b", b.as_str()),
                    ],
                )?;
            }
            w.elem("a:stretch", &[], |w| w.empty("a:fillRect", &[]))
        })?;
        w.elem("p:spPr", &[], |w| {
            write_rect_xfrm(w, placement_rect)?;
            write_rect_or_round_rect_geom(w, clamped_radius, placement_w, placement_h)?;
            write_no_ln(w)
        })
    })
}

/// Writes `<a:blip r:embed="...">` with strict ECMA-376 XSD order:
/// `<a:alphaModFix>` strictly before `<a:extLst>`.
fn write_blip(
    w: &mut XmlWriter,
    primary_rid: &str,
    alpha_mod: Option<ThousandthsPct>,
    svg_rid: Option<&str>,
) -> Result<(), F10Error> {
    if alpha_mod.is_none() && svg_rid.is_none() {
        return w.empty("a:blip", &[("r:embed", primary_rid)]);
    }
    w.elem("a:blip", &[("r:embed", primary_rid)], |w| {
        if let Some(amt) = alpha_mod {
            let amt_str = amt.to_string();
            w.empty("a:alphaModFix", &[("amt", amt_str.as_str())])?;
        }
        if let Some(svg_embed) = svg_rid {
            w.elem("a:extLst", &[], |w| {
                w.elem("a:ext", &[("uri", SVG_BLIP_EXT_URI)], |w| {
                    w.empty(
                        "asvg:svgBlip",
                        &[("xmlns:asvg", XMLNS_ASVG), ("r:embed", svg_embed)],
                    )
                })
            })?;
        }
        Ok(())
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SrcRectCrop {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}

/// Computes `fit: "cover"` `<a:srcRect>` crop fractions in `0..=100_000` with guaranteed
/// `l + r < 100_000` and `t + b < 100_000`, returning `None` when all four sides are `0`.
fn compute_cover_src_rect(slot: Rect, draw: Rect) -> Result<Option<SrcRectCrop>, F10Error> {
    let dw = f64::from(draw.width().get());
    let dh = f64::from(draw.height().get());
    if !dw.is_finite() || !dh.is_finite() || dw <= 0.0 || dh <= 0.0 {
        return Ok(None);
    }

    let rx = f64::from(slot.x().get());
    let ry = f64::from(slot.y().get());
    let rw = f64::from(slot.width().get());
    let rh = f64::from(slot.height().get());
    let dx = f64::from(draw.x().get());
    let dy = f64::from(draw.y().get());

    let l_raw = ThousandthsPct::from_unit_interval(((rx - dx) / dw).clamp(0.0, 1.0))?.get();
    let r_raw =
        ThousandthsPct::from_unit_interval((((dx + dw) - (rx + rw)) / dw).clamp(0.0, 1.0))?.get();
    let t_raw = ThousandthsPct::from_unit_interval(((ry - dy) / dh).clamp(0.0, 1.0))?.get();
    let b_raw =
        ThousandthsPct::from_unit_interval((((dy + dh) - (ry + rh)) / dh).clamp(0.0, 1.0))?.get();

    let (l, r) = clamp_crop_pair(l_raw, r_raw);
    let (t, b) = clamp_crop_pair(t_raw, b_raw);

    if l == 0 && t == 0 && r == 0 && b == 0 {
        Ok(None)
    } else {
        Ok(Some(SrcRectCrop { l, t, r, b }))
    }
}

fn clamp_crop_pair(a: i32, b: i32) -> (i32, i32) {
    let a = a.clamp(0, FULL_PCT_100K);
    let b = b.clamp(0, FULL_PCT_100K);
    let max_sum = FULL_PCT_100K - 1;
    if a + b <= max_sum {
        return (a, b);
    }
    let excess = (a + b) - max_sum;
    let sub_a = (excess / 2).min(a);
    let rem = excess - sub_a;
    let sub_b = rem.min(b);
    let rem2 = rem - sub_b;
    let a_final = a - sub_a - rem2.min(a - sub_a);
    let b_final = b - sub_b;
    (a_final, b_final)
}

/// Applies EXIF orientation `1..=8` in pixel space with exact parity to PDF `exif_image_transform`.
fn apply_exif_orientation(decoded: &DecodedRasterPixels) -> Result<(u32, u32, Vec<u8>), F10Error> {
    let w = usize::try_from(decoded.width).map_err(|_| F10Error::PptxEmitFailed {
        reason: "decoded image width exceeds usize".to_owned(),
    })?;
    let h = usize::try_from(decoded.height).map_err(|_| F10Error::PptxEmitFailed {
        reason: "decoded image height exceeds usize".to_owned(),
    })?;
    let bpp = match decoded.format {
        DecodedPixelFormat::Gray8 => 1_usize,
        DecodedPixelFormat::Rgb8 => 3_usize,
        DecodedPixelFormat::Rgba8 => 4_usize,
    };
    let expected_len = w
        .checked_mul(h)
        .and_then(|px| px.checked_mul(bpp))
        .ok_or_else(|| F10Error::PptxEmitFailed {
            reason: "decoded image pixel buffer size overflow".to_owned(),
        })?;
    if decoded.pixels.len() != expected_len {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "decoded pixel buffer length mismatch: expected {expected_len}, got {}",
                decoded.pixels.len()
            ),
        });
    }

    if decoded.orientation == ExifOrientation::Normal {
        return Ok((decoded.width, decoded.height, decoded.pixels.clone()));
    }

    let (out_w, _out_h) = if decoded.orientation.swaps_axes() {
        (h, w)
    } else {
        (w, h)
    };
    let mut out = vec![0_u8; expected_len];

    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = match decoded.orientation {
                ExifOrientation::Normal => (x, y),
                ExifOrientation::FlipH => (w - 1 - x, y),
                ExifOrientation::Rotate180 => (w - 1 - x, h - 1 - y),
                ExifOrientation::FlipV => (x, h - 1 - y),
                ExifOrientation::Transpose => (y, x),
                ExifOrientation::Rotate90Cw => (h - 1 - y, x),
                ExifOrientation::Transverse => (h - 1 - y, w - 1 - x),
                ExifOrientation::Rotate270Cw => (y, w - 1 - x),
            };
            let src_off = (y * w + x) * bpp;
            let dst_off = (dy * out_w + dx) * bpp;
            let (Some(src_px), Some(dst_px)) = (
                decoded.pixels.get(src_off..src_off + bpp),
                out.get_mut(dst_off..dst_off + bpp),
            ) else {
                return Err(F10Error::PptxEmitFailed {
                    reason: "EXIF pixel buffer offset out of bounds".to_owned(),
                });
            };
            dst_px.copy_from_slice(src_px);
        }
    }

    let (out_w_u32, out_h_u32) = if decoded.orientation.swaps_axes() {
        (decoded.height, decoded.width)
    } else {
        (decoded.width, decoded.height)
    };
    Ok((out_w_u32, out_h_u32, out))
}

fn encode_png(
    width: u32,
    height: u32,
    format: DecodedPixelFormat,
    pixels: &[u8],
) -> Result<Vec<u8>, F10Error> {
    let color_type = match format {
        DecodedPixelFormat::Gray8 => png::ColorType::Grayscale,
        DecodedPixelFormat::Rgb8 => png::ColorType::Rgb,
        DecodedPixelFormat::Rgba8 => png::ColorType::Rgba,
    };
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color_type);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|err| F10Error::PptxEmitFailed {
                reason: format!("failed to write PNG header ({width}x{height}): {err}"),
            })?;
        writer
            .write_image_data(pixels)
            .map_err(|err| F10Error::PptxEmitFailed {
                reason: format!("failed to write PNG image data ({width}x{height}): {err}"),
            })?;
    }
    Ok(out)
}

#[cfg(feature = "svg")]
fn compute_svg_raster_size(
    natural_width: f64,
    natural_height: f64,
    max_draw_w_pt: f64,
    max_draw_h_pt: f64,
) -> Result<(u32, u32), F10Error> {
    if !natural_width.is_finite()
        || !natural_height.is_finite()
        || natural_width <= 0.0
        || natural_height <= 0.0
        || !max_draw_w_pt.is_finite()
        || !max_draw_h_pt.is_finite()
        || max_draw_w_pt <= 0.0
        || max_draw_h_pt <= 0.0
    {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "invalid SVG rasterization dimensions (natural={natural_width}x{natural_height}, max_draw={max_draw_w_pt}x{max_draw_h_pt})"
            ),
        });
    }

    let max_edge = f64::from(SVG_FALLBACK_MAX_EDGE_PX);
    let scale_x = (max_draw_w_pt * SVG_FALLBACK_SCALE_PX_PER_PT) / natural_width;
    let scale_y = (max_draw_h_pt * SVG_FALLBACK_SCALE_PX_PER_PT) / natural_height;
    let desired_scale = scale_x.max(scale_y);
    let max_nat = natural_width.max(natural_height);
    let max_allowed_scale = max_edge / max_nat;
    let scale = if desired_scale.is_finite() {
        desired_scale.min(max_allowed_scale)
    } else {
        max_allowed_scale
    };

    let px_w = (natural_width * scale).round().clamp(1.0, max_edge) as u32;
    let px_h = (natural_height * scale).round().clamp(1.0, max_edge) as u32;
    Ok((px_w, px_h))
}

#[cfg(feature = "svg")]
fn rasterize_svg_to_png(
    tree: &usvg::Tree,
    asset_key: &str,
    natural_width: f64,
    natural_height: f64,
    max_draw_w_pt: f64,
    max_draw_h_pt: f64,
) -> Result<Vec<u8>, F10Error> {
    let (px_w, px_h) =
        compute_svg_raster_size(natural_width, natural_height, max_draw_w_pt, max_draw_h_pt)?;
    let mut pixmap =
        tiny_skia::Pixmap::new(px_w, px_h).ok_or_else(|| F10Error::PptxEmitFailed {
            reason: format!("failed to allocate {px_w}x{px_h} SVG rasterization pixmap"),
        })?;
    let sx = (px_w as f32) / tree.size().width();
    let sy = (px_h as f32) / tree.size().height();
    if !sx.is_finite() || !sy.is_finite() || sx <= 0.0 || sy <= 0.0 {
        return Err(F10Error::PptxEmitFailed {
            reason: format!("invalid SVG rasterization scale ({sx}, {sy})"),
        });
    }
    let transform = tiny_skia::Transform::from_scale(sx, sy);
    render_static_svg_tree(
        tree,
        transform,
        &mut pixmap.as_mut(),
        asset_key,
        EmitTarget::Pptx,
    )?;
    pixmap.encode_png().map_err(|err| F10Error::PptxEmitFailed {
        reason: format!("failed to encode rasterized SVG PNG: {err}"),
    })
}

#[cfg(test)]
mod tests {
    use crate::compiler::emit::pptx::image::{
        SrcRectCrop, apply_exif_orientation, clamp_crop_pair, compute_cover_src_rect, write_blip,
    };
    use crate::compiler::emit::pptx::units::ThousandthsPct;
    use crate::compiler::emit::pptx::xml::XmlWriter;
    use crate::geometry::{Point, Pt, Rect, Size};
    use crate::images::{DecodedPixelFormat, DecodedRasterPixels, ExifOrientation};

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_origin_size(
            Point {
                x: Pt::new("x", x).unwrap(),
                y: Pt::new("y", y).unwrap(),
            },
            Size::new(Pt::new("w", w).unwrap(), Pt::new("h", h).unwrap()).unwrap(),
        )
    }

    #[test]
    fn exif_pixel_transform_matches_pdf_matrix_for_all_8_orientations_and_formats() {
        let w = 3_u32;
        let h = 2_u32;
        // 3x2 distinct pixels:
        // row 0: [0, 1, 2]
        // row 1: [3, 4, 5]
        let expected_corners: [(ExifOrientation, (u32, u32), [u8; 4]); 8] = [
            // [TL, TR, BL, BR] pixel ids
            (ExifOrientation::Normal, (3, 2), [0, 2, 3, 5]),
            (ExifOrientation::FlipH, (3, 2), [2, 0, 5, 3]),
            (ExifOrientation::Rotate180, (3, 2), [5, 3, 2, 0]),
            (ExifOrientation::FlipV, (3, 2), [3, 5, 0, 2]),
            (ExifOrientation::Transpose, (2, 3), [0, 3, 2, 5]),
            (ExifOrientation::Rotate90Cw, (2, 3), [3, 0, 5, 2]),
            (ExifOrientation::Transverse, (2, 3), [5, 2, 3, 0]),
            (ExifOrientation::Rotate270Cw, (2, 3), [2, 5, 0, 3]),
        ];

        for format in [
            DecodedPixelFormat::Gray8,
            DecodedPixelFormat::Rgb8,
            DecodedPixelFormat::Rgba8,
        ] {
            let bpp = match format {
                DecodedPixelFormat::Gray8 => 1_usize,
                DecodedPixelFormat::Rgb8 => 3_usize,
                DecodedPixelFormat::Rgba8 => 4_usize,
            };
            let mut src_pixels = Vec::with_capacity((w * h) as usize * bpp);
            for id in 0_u8..6 {
                for ch in 0..bpp {
                    src_pixels.push(id * 30 + (ch as u8) * 7 + 10);
                }
            }

            for (orientation, (exp_w, exp_h), [tl, tr, bl, br]) in expected_corners {
                let decoded = DecodedRasterPixels {
                    width: w,
                    height: h,
                    format,
                    pixels: src_pixels.clone(),
                    orientation,
                };
                let (out_w, out_h, out) = apply_exif_orientation(&decoded).unwrap();
                assert_eq!((out_w, out_h), (exp_w, exp_h), "{orientation:?} {format:?}");

                let sample = |x: u32, y: u32| -> &[u8] {
                    let off = ((y * out_w + x) as usize) * bpp;
                    &out[off..off + bpp]
                };
                let expected_px = |id: u8| -> &[u8] {
                    let off = usize::from(id) * bpp;
                    &src_pixels[off..off + bpp]
                };
                assert_eq!(sample(0, 0), expected_px(tl), "{orientation:?} TL");
                assert_eq!(sample(out_w - 1, 0), expected_px(tr), "{orientation:?} TR");
                assert_eq!(sample(0, out_h - 1), expected_px(bl), "{orientation:?} BL");
                assert_eq!(
                    sample(out_w - 1, out_h - 1),
                    expected_px(br),
                    "{orientation:?} BR"
                );
            }
        }
    }

    #[test]
    fn cover_src_rect_computes_crops_omits_exact_fit_and_clamps_extremes() {
        // Horizontal crop: 200x100 drawn centered in 100x100 slot -> l=25000, r=25000.
        let horiz = compute_cover_src_rect(
            rect(10.0, 20.0, 100.0, 100.0),
            rect(-40.0, 20.0, 200.0, 100.0),
        )
        .unwrap();
        assert_eq!(
            horiz,
            Some(SrcRectCrop {
                l: 25_000,
                t: 0,
                r: 25_000,
                b: 0
            })
        );

        // Vertical crop: 100x200 drawn centered in 100x100 slot -> t=25000, b=25000.
        let vert = compute_cover_src_rect(
            rect(10.0, 20.0, 100.0, 100.0),
            rect(10.0, -30.0, 100.0, 200.0),
        )
        .unwrap();
        assert_eq!(
            vert,
            Some(SrcRectCrop {
                l: 0,
                t: 25_000,
                r: 0,
                b: 25_000
            })
        );

        // Aspect-exact cover -> None (omit `<a:srcRect>`).
        assert_eq!(
            compute_cover_src_rect(rect(10.0, 20.0, 100.0, 50.0), rect(10.0, 20.0, 100.0, 50.0))
                .unwrap(),
            None
        );

        // Extreme aspect rounding where both sides would round to 50_000 must stay `< 100_000`.
        let extreme = compute_cover_src_rect(
            rect(0.0, 0.0, 1.0, 100.0),
            rect(-500_000.0, 0.0, 1_000_001.0, 100.0),
        )
        .unwrap()
        .unwrap();
        assert!(extreme.l + extreme.r < 100_000);
        assert!(extreme.t + extreme.b < 100_000);

        for (a, b) in [
            (50_000, 50_000),
            (100_000, 0),
            (0, 100_000),
            (100_000, 100_000),
        ] {
            let (ca, cb) = clamp_crop_pair(a, b);
            assert!((0..=100_000).contains(&ca));
            assert!((0..=100_000).contains(&cb));
            assert!(ca + cb < 100_000);
        }
    }

    #[test]
    fn write_blip_orders_alpha_mod_fix_strictly_before_ext_lst() {
        let mut w = XmlWriter::new();
        let alpha = ThousandthsPct::from_unit_interval(0.25).unwrap();
        w.elem("root", &[], |w| {
            write_blip(w, "rId2", Some(alpha), Some("rId3"))
        })
        .unwrap();
        let xml = String::from_utf8(w.finish().unwrap()).unwrap();
        let alpha_pos = xml.find("<a:alphaModFix amt=\"25000\"/>").unwrap();
        let ext_pos = xml.find("<a:extLst>").unwrap();
        assert!(alpha_pos < ext_pos);
        assert!(xml.contains(r#"<asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rId3"/>"#));

        // Full opacity + no SVG -> self-closing `<a:blip r:embed="rId2"/>`.
        let mut w2 = XmlWriter::new();
        w2.elem("root", &[], |w| write_blip(w, "rId2", None, None))
            .unwrap();
        let xml2 = String::from_utf8(w2.finish().unwrap()).unwrap();
        assert!(xml2.contains(r#"<a:blip r:embed="rId2"/>"#));
        assert!(!xml2.contains("alphaModFix"));
        assert!(!xml2.contains("extLst"));
    }

    #[cfg(feature = "svg")]
    #[test]
    fn compute_svg_raster_size_scales_2x_clamps_2048_and_floors_1px() {
        use crate::compiler::emit::pptx::image::compute_svg_raster_size;
        use crate::error::ErrorCode;

        // Exact 2x at max placement (300x150pt -> 600x300px).
        assert_eq!(
            compute_svg_raster_size(100.0, 50.0, 300.0, 150.0).unwrap(),
            (600, 300)
        );
        // Oversized placement (>1024pt) clamps max edge to 2048px preserving natural aspect.
        assert_eq!(
            compute_svg_raster_size(200.0, 100.0, 1500.0, 750.0).unwrap(),
            (2048, 1024)
        );
        assert_eq!(
            compute_svg_raster_size(100.0, 200.0, 1500.0, 3000.0).unwrap(),
            (1024, 2048)
        );
        // Tiny placement floors at 1px.
        assert_eq!(
            compute_svg_raster_size(100.0, 50.0, 0.01, 0.005).unwrap(),
            (1, 1)
        );
        // Extreme aspect floors short edge at 1px while clamping long edge at 2048px.
        assert_eq!(
            compute_svg_raster_size(5000.0, 1.0, 2500.0, 0.5).unwrap(),
            (2048, 1)
        );
        // Invalid inputs fail fast with PptxEmitFailed.
        assert_eq!(
            compute_svg_raster_size(0.0, 10.0, 10.0, 10.0)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );
        assert_eq!(
            compute_svg_raster_size(10.0, 10.0, f64::NAN, 10.0)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );
    }

    #[test]
    fn materialize_borrows_passthrough_media_and_owns_transcoded_payloads() {
        use std::borrow::Cow;

        use f10_fonts::DEFAULT_LATIN_FONTS;
        use serde_json::json;

        use crate::compiler::bind::{BoundNode, bind_document};
        use crate::compiler::emit::pptx::context::SlideContext;
        use crate::compiler::emit::pptx::image::{ImageEmitRequest, MediaRegistry, emit_image};
        use crate::compiler::ingest::ingest_json;
        use crate::fonts::FontSet;
        use crate::images::ImageAssets;
        use crate::test_support::image_fixtures::{
            TiffByteOrder, make_jpeg_with_orientation, make_png_rgb, make_webp_rgb,
        };

        let mut fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }

        let mut images = ImageAssets::new();
        images.insert("png", make_png_rgb(8, 6));
        images.insert(
            "jpg1",
            make_jpeg_with_orientation(8, 6, TiffByteOrder::Little, 1),
        );
        images.insert(
            "jpg6",
            make_jpeg_with_orientation(8, 6, TiffByteOrder::Little, 6),
        );
        images.insert("webp", make_webp_rgb(8, 6));
        #[cfg(feature = "svg")]
        {
            use crate::test_support::image_fixtures::make_svgz;
            let plain_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"##;
            let mut bom_svg = b"\xEF\xBB\xBF".to_vec();
            bom_svg.extend_from_slice(plain_svg.as_bytes());
            images.insert("svg_bom", bom_svg);
            images.insert("svgz", make_svgz(plain_svg));
        }

        let base_children = vec![
            json!({ "node": { "type": "box", "width": 40.0, "height": 30.0, "child": { "type": "image", "key": "png", "fit": "contain" } } }),
            json!({ "node": { "type": "box", "width": 40.0, "height": 30.0, "child": { "type": "image", "key": "jpg1", "fit": "contain" } } }),
            json!({ "node": { "type": "box", "width": 40.0, "height": 30.0, "child": { "type": "image", "key": "jpg6", "fit": "contain" } } }),
            json!({ "node": { "type": "box", "width": 40.0, "height": 30.0, "child": { "type": "image", "key": "webp", "fit": "contain" } } }),
        ];
        #[cfg(feature = "svg")]
        let children = {
            let mut all = base_children;
            all.push(json!({ "node": { "type": "box", "width": 40.0, "height": 20.0, "child": { "type": "image", "key": "svg_bom", "fit": "contain" } } }));
            all.push(json!({ "node": { "type": "box", "width": 40.0, "height": 20.0, "child": { "type": "image", "key": "svgz", "fit": "contain" } } }));
            all
        };
        #[cfg(not(feature = "svg"))]
        let children = base_children;

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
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
            "pages": [{ "type": "page", "root": { "type": "row", "children": children } }]
        });

        let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
        let bound = bind_document(validated, &fonts, &images).unwrap();

        let mut slide_ctx = SlideContext::new();
        let mut media = MediaRegistry::new();
        let mut w = XmlWriter::new();
        w.elem("root", &[], |w| {
            for node in bound.nodes() {
                if let BoundNode::Image(bound_image) = &node.kind {
                    emit_image(
                        w,
                        &bound,
                        &mut slide_ctx,
                        &mut media,
                        ImageEmitRequest {
                            node_id: node.id,
                            bound_image,
                            rect: rect(0.0, 0.0, 40.0, 20.0),
                            draw_rect: rect(0.0, 0.0, 40.0, 20.0),
                            corner_radius: 0.0,
                            inherited_opacity: 1.0,
                        },
                    )?;
                }
            }
            Ok(())
        })
        .unwrap();

        let materialized = media.materialize(&bound).unwrap();
        // image1.png (PNG passthrough) & image2.jpg (EXIF-1 JPEG passthrough) borrow directly from `bound`.
        assert!(matches!(materialized.parts[0].bytes, Cow::Borrowed(_)));
        assert!(std::ptr::eq(
            materialized.parts[0].bytes.as_ref().as_ptr(),
            bound
                .image(crate::compiler::bind::ImageAssetId::new(0))
                .unwrap()
                .raw_bytes
                .as_ref()
                .as_ptr()
        ));
        assert!(matches!(materialized.parts[1].bytes, Cow::Borrowed(_)));
        assert!(std::ptr::eq(
            materialized.parts[1].bytes.as_ref().as_ptr(),
            bound
                .image(crate::compiler::bind::ImageAssetId::new(1))
                .unwrap()
                .raw_bytes
                .as_ref()
                .as_ptr()
        ));
        // image3.png (EXIF-6 JPEG transcode) & image4.png (WebP transcode) own newly encoded buffers.
        assert!(matches!(materialized.parts[2].bytes, Cow::Owned(_)));
        assert!(matches!(materialized.parts[3].bytes, Cow::Owned(_)));

        #[cfg(feature = "svg")]
        {
            // image5.svg (BOM-stripped plain UTF-8 SVG) borrows directly from `bound`; its fallback PNG is owned.
            assert_eq!(materialized.parts[4].archive_path, "ppt/media/image5.svg");
            assert!(matches!(materialized.parts[4].bytes, Cow::Borrowed(_)));
            assert!(std::ptr::eq(
                materialized.parts[4].bytes.as_ref().as_ptr(),
                bound
                    .image(crate::compiler::bind::ImageAssetId::new(4))
                    .unwrap()
                    .raw_bytes
                    .as_ref()[3..]
                    .as_ptr()
            ));
            assert_eq!(
                materialized.parts[5].archive_path,
                "ppt/media/image5_fallback.png"
            );
            assert!(matches!(materialized.parts[5].bytes, Cow::Owned(_)));
            // image6.svg (gunzipped SVGZ) and its fallback PNG are owned.
            assert_eq!(materialized.parts[6].archive_path, "ppt/media/image6.svg");
            assert!(matches!(materialized.parts[6].bytes, Cow::Owned(_)));
            assert_eq!(
                materialized.parts[7].archive_path,
                "ppt/media/image6_fallback.png"
            );
            assert!(matches!(materialized.parts[7].bytes, Cow::Owned(_)));
        }
    }
}
