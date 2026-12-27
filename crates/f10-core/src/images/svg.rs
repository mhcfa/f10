//! Hermetic Pass 2 SVG/SVGZ decoding, embedded `data:` URI validation, and vector-only intrinsic bounds checks.

#[cfg(any(feature = "pptx", test))]
use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use indexmap::{IndexMap, IndexSet};

use crate::fonts::FontSet;
use crate::geometry::{Pt, Rect};
use crate::images::{
    DecodedImage, DecodedImagePayload, ImageBytes, ImageFormat, decode_jpeg, decode_png,
    decode_webp, detect_image_format,
};
use crate::spec::ImageFit;

/// Maximum finite coordinate/extent magnitude accepted for SVG geometry and transforms.
pub(crate) const MAX_SVG_COORD: f32 = 1.0e9;

/// Minimum finite non-zero extent accepted for SVG viewBoxes, masks, patterns, and nested SVGs.
const MIN_SVG_EXTENT: f32 = 1.0e-6;

fn record_svg_data_error(slot: &Mutex<Option<String>>, message: String) {
    if let Ok(mut guard) = slot.lock()
        && guard.is_none()
    {
        *guard = Some(message);
    }
}

fn validate_embedded_svg_data_uri(
    mime: &str,
    data: Arc<Vec<u8>>,
    opts: &usvg::Options,
    first_error: &Mutex<Option<String>>,
) -> Option<usvg::ImageKind> {
    if data.is_empty() {
        record_svg_data_error(first_error, "embedded SVG data URI is empty".to_owned());
        return None;
    }

    let normalized_mime = mime.to_ascii_lowercase();
    let format = match normalized_mime.as_str() {
        "image/png" => ImageFormat::Png,
        "image/jpeg" | "image/jpg" => ImageFormat::Jpeg,
        "image/webp" => ImageFormat::Webp,
        "image/svg+xml" => ImageFormat::Svg,
        "text/plain" => match detect_image_format(&data) {
            Some(fmt) => fmt,
            None => {
                record_svg_data_error(
                    first_error,
                    "unsupported or unrecognized embedded SVG data:text/plain payload".to_owned(),
                );
                return None;
            }
        },
        other => {
            record_svg_data_error(
                first_error,
                format!("unsupported embedded SVG data URI media type '{other}'"),
            );
            return None;
        }
    };

    let image_bytes =
        ImageBytes::from_shared(Arc::clone(&data) as Arc<dyn AsRef<[u8]> + Send + Sync>);
    match format {
        ImageFormat::Png => match decode_png(&image_bytes) {
            Ok(_) => Some(usvg::ImageKind::PNG(data)),
            Err(err) => {
                record_svg_data_error(
                    first_error,
                    format!("invalid embedded SVG data:image/png: {err}"),
                );
                None
            }
        },
        ImageFormat::Jpeg => match decode_jpeg(&image_bytes) {
            Ok(_) => Some(usvg::ImageKind::JPEG(data)),
            Err(err) => {
                record_svg_data_error(
                    first_error,
                    format!("invalid embedded SVG data:image/jpeg: {err}"),
                );
                None
            }
        },
        ImageFormat::Webp => match decode_webp(&image_bytes) {
            Ok(_) => Some(usvg::ImageKind::WEBP(data)),
            Err(err) => {
                record_svg_data_error(
                    first_error,
                    format!("invalid embedded SVG data:image/webp: {err}"),
                );
                None
            }
        },
        ImageFormat::Svg => match usvg::Tree::from_data_nested(&data, opts) {
            Ok(nested_tree) => {
                let w = nested_tree.size().width();
                let h = nested_tree.size().height();
                if !w.is_finite()
                    || !h.is_finite()
                    || !(MIN_SVG_EXTENT..=MAX_SVG_COORD).contains(&w)
                    || !(MIN_SVG_EXTENT..=MAX_SVG_COORD).contains(&h)
                {
                    record_svg_data_error(
                        first_error,
                        format!(
                            "embedded SVG data:image/svg+xml dimensions ({w} x {h}) outside allowed range ({MIN_SVG_EXTENT}..={MAX_SVG_COORD})"
                        ),
                    );
                    return None;
                }
                Some(usvg::ImageKind::SVG(nested_tree))
            }
            Err(err) => {
                record_svg_data_error(
                    first_error,
                    format!("invalid embedded SVG data:image/svg+xml: {err}"),
                );
                None
            }
        },
    }
}

pub(super) fn decode_svg(data: &ImageBytes, fonts: &FontSet) -> Result<DecodedImage, String> {
    let first_data_uri_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let resolver_error_slot = Arc::clone(&first_data_uri_error);

    let mut options = usvg::Options {
        resources_dir: None,
        fontdb: fonts.svg_fontdb(),
        ..usvg::Options::default()
    };
    options.image_href_resolver.resolve_data = Box::new(move |mime, embedded, opts| {
        validate_embedded_svg_data_uri(mime, embedded, opts, &resolver_error_slot)
    });
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);

    let tree = usvg::Tree::from_data(data.as_ref(), &options)
        .map_err(|err| format!("invalid SVG image: {err}"))?;

    if let Ok(mut guard) = first_data_uri_error.lock()
        && let Some(err) = guard.take()
    {
        return Err(err);
    }

    let content_bbox = validate_svg_tree_intrinsic(&tree)?;
    let has_visible_content = svg_group_has_visible_content(tree.root());
    let size = tree.size();
    let natural_width = f64::from(size.width());
    let natural_height = f64::from(size.height());

    Ok(DecodedImage {
        format: ImageFormat::Svg,
        natural_width,
        natural_height,
        #[cfg(any(feature = "pptx", feature = "raster", test))]
        raw_bytes: data.clone(),
        payload: DecodedImagePayload::Svg {
            tree: Arc::new(tree),
            has_visible_content,
            content_bbox,
        },
    })
}

/// Walks the entire `usvg::Tree` — including direct children, `<mask>` (and nested masks),
/// `<clipPath>` (and nested clip paths), and `<pattern>` fills/strokes — returning `true` if any
/// `Node::Text`, `ImageKind::WEBP`, or nested `ImageKind::SVG` is present.
///
/// Desktop PowerPoint's native SVG renderer lacks access to hermetic `FontSet` faces and does not
/// render embedded `data:image/webp` or recursive nested `data:image/svg+xml` payloads, so any of
/// these routes through `resvg` + `tiny-skia` PNG rasterization.
#[cfg(any(feature = "pptx", test))]
pub(crate) fn svg_requires_raster_fallback(tree: &usvg::Tree) -> bool {
    group_requires_raster_fallback(tree.root())
}

#[cfg(any(feature = "pptx", test))]
fn group_requires_raster_fallback(group: &usvg::Group) -> bool {
    if let Some(clip_path) = group.clip_path()
        && clip_path_requires_raster_fallback(clip_path)
    {
        return true;
    }
    if let Some(mask) = group.mask()
        && mask_requires_raster_fallback(mask)
    {
        return true;
    }

    for child in group.children() {
        match child {
            usvg::Node::Group(g) => {
                if group_requires_raster_fallback(g) {
                    return true;
                }
            }
            usvg::Node::Path(path) => {
                if let Some(fill) = path.fill()
                    && paint_requires_raster_fallback(fill.paint())
                {
                    return true;
                }
                if let Some(stroke) = path.stroke()
                    && paint_requires_raster_fallback(stroke.paint())
                {
                    return true;
                }
            }
            usvg::Node::Image(img) => match img.kind() {
                usvg::ImageKind::WEBP(_) | usvg::ImageKind::SVG(_) => return true,
                usvg::ImageKind::JPEG(_) | usvg::ImageKind::PNG(_) | usvg::ImageKind::GIF(_) => {}
            },
            usvg::Node::Text(_) => return true,
        }
    }
    false
}

#[cfg(any(feature = "pptx", test))]
fn clip_path_requires_raster_fallback(clip_path: &usvg::ClipPath) -> bool {
    if let Some(nested) = clip_path.clip_path()
        && clip_path_requires_raster_fallback(nested)
    {
        return true;
    }
    group_requires_raster_fallback(clip_path.root())
}

#[cfg(any(feature = "pptx", test))]
fn mask_requires_raster_fallback(mask: &usvg::Mask) -> bool {
    if let Some(nested) = mask.mask()
        && mask_requires_raster_fallback(nested)
    {
        return true;
    }
    group_requires_raster_fallback(mask.root())
}

#[cfg(any(feature = "pptx", test))]
fn paint_requires_raster_fallback(paint: &usvg::Paint) -> bool {
    match paint {
        usvg::Paint::Color(_) | usvg::Paint::LinearGradient(_) | usvg::Paint::RadialGradient(_) => {
            false
        }
        usvg::Paint::Pattern(pat) => group_requires_raster_fallback(pat.root()),
    }
}

/// Extracts uncompressed, BOM-stripped, UTF-8 validated SVG bytes from plain SVG or gzipped SVGZ.
///
/// Plain (non-gzipped) SVG inputs return a zero-copy `Cow::Borrowed` slice (after stripping any
/// optional leading UTF-8 BOM), while gunzipped SVGZ inputs return `Cow::Owned`.
#[cfg(any(feature = "pptx", test))]
pub(crate) fn extract_plain_svg_bytes(raw_bytes: &[u8]) -> Result<Cow<'_, [u8]>, String> {
    use std::io::Read as _;

    if raw_bytes.starts_with(&[0x1F, 0x8B]) {
        let mut decoder = flate2::read::GzDecoder::new(raw_bytes);
        let mut out = Vec::with_capacity(raw_bytes.len().saturating_mul(2));
        decoder
            .read_to_end(&mut out)
            .map_err(|err| format!("failed to gunzip SVGZ bytes: {err}"))?;
        if out.starts_with(b"\xEF\xBB\xBF") {
            out.drain(..3);
        }
        if out.is_empty() {
            return Err("SVG payload is empty".to_owned());
        }
        std::str::from_utf8(&out)
            .map_err(|err| format!("SVG payload is not valid UTF-8: {err}"))?;
        return Ok(Cow::Owned(out));
    }

    let stripped = raw_bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(raw_bytes);
    if stripped.is_empty() {
        return Err("SVG payload is empty".to_owned());
    }
    std::str::from_utf8(stripped)
        .map_err(|err| format!("SVG payload is not valid UTF-8: {err}"))?;
    Ok(Cow::Borrowed(stripped))
}

fn svg_group_has_visible_content(group: &usvg::Group) -> bool {
    group.children().iter().any(|node| match node {
        usvg::Node::Group(child) => svg_group_has_visible_content(child),
        usvg::Node::Path(path) => {
            path.is_visible() && (path.fill().is_some() || path.stroke().is_some())
        }
        usvg::Node::Image(image) => {
            if !image.is_visible() {
                return false;
            }
            match image.kind() {
                usvg::ImageKind::JPEG(_)
                | usvg::ImageKind::PNG(_)
                | usvg::ImageKind::GIF(_)
                | usvg::ImageKind::WEBP(_) => true,
                usvg::ImageKind::SVG(sub_tree) => svg_group_has_visible_content(sub_tree.root()),
            }
        }
        usvg::Node::Text(text) => text.layouted().iter().any(|span| {
            span.visible
                && ((!span.positioned_glyphs.is_empty()
                    && (span.fill.is_some() || span.stroke.is_some()))
                    || span.underline.is_some()
                    || span.overline.is_some()
                    || span.line_through.is_some())
        }),
    })
}

fn check_svg_coord(value: f32, label: &str) -> Result<(), String> {
    if !value.is_finite() || value.abs() > MAX_SVG_COORD {
        return Err(format!(
            "{label} ({value}) exceeds SVG coordinate limit (±{MAX_SVG_COORD})"
        ));
    }
    Ok(())
}

fn check_svg_extent(value: f32, label: &str) -> Result<(), String> {
    if !value.is_finite() || !(MIN_SVG_EXTENT..=MAX_SVG_COORD).contains(&value) {
        return Err(format!(
            "{label} ({value}) outside allowed SVG extent ({MIN_SVG_EXTENT}..={MAX_SVG_COORD})"
        ));
    }
    Ok(())
}

fn check_svg_transform(ts: usvg::Transform, label: &str) -> Result<(), String> {
    for (name, val) in [
        ("sx", ts.sx),
        ("ky", ts.ky),
        ("kx", ts.kx),
        ("sy", ts.sy),
        ("tx", ts.tx),
        ("ty", ts.ty),
    ] {
        check_svg_coord(val, &format!("{label} ({name})"))?;
    }
    Ok(())
}

fn check_svg_rect_bounds(rect: usvg::Rect, label: &str) -> Result<(), String> {
    check_svg_coord(rect.left(), label)?;
    check_svg_coord(rect.top(), label)?;
    check_svg_coord(rect.right(), label)?;
    check_svg_coord(rect.bottom(), label)?;
    check_svg_coord(rect.width(), label)?;
    check_svg_coord(rect.height(), label)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct SvgLocalSpace {
    form_ts: usvg::Transform,
    track_bbox: bool,
}

impl SvgLocalSpace {
    fn root() -> Self {
        Self {
            form_ts: usvg::Transform::identity(),
            track_bbox: true,
        }
    }

    fn detached_identity() -> Self {
        Self {
            form_ts: usvg::Transform::identity(),
            track_bbox: false,
        }
    }

    fn with_form_ts(self, form_ts: usvg::Transform) -> Self {
        Self { form_ts, ..self }
    }

    fn detached(self) -> Self {
        Self {
            track_bbox: false,
            ..self
        }
    }
}

struct SvgIntrinsicValidator {
    content_bbox: usvg::Rect,
}

impl SvgIntrinsicValidator {
    fn new(viewbox_rect: usvg::Rect) -> Self {
        Self {
            content_bbox: viewbox_rect,
        }
    }

    fn expand_content_bbox(&mut self, rect: usvg::Rect, label: &str) -> Result<(), String> {
        let Some(merged) = usvg::Rect::from_ltrb(
            self.content_bbox.left().min(rect.left()),
            self.content_bbox.top().min(rect.top()),
            self.content_bbox.right().max(rect.right()),
            self.content_bbox.bottom().max(rect.bottom()),
        ) else {
            return Err(format!("{label} overflows SVG bounding box"));
        };
        check_svg_rect_bounds(merged, label)?;
        self.content_bbox = merged;
        Ok(())
    }

    fn check_ltrb(
        &mut self,
        [left, top, right, bottom]: [f32; 4],
        space: SvgLocalSpace,
        label: &str,
    ) -> Result<(), String> {
        check_svg_coord(left, label)?;
        check_svg_coord(top, label)?;
        check_svg_coord(right, label)?;
        check_svg_coord(bottom, label)?;

        let Some(raw) = usvg::Rect::from_ltrb(left, top, right, bottom) else {
            return Err(format!(
                "{label} ({left}, {top}, {right}, {bottom}) overflows SVG coordinate space"
            ));
        };
        check_svg_rect_bounds(raw, label)?;

        check_svg_transform(space.form_ts, label)?;
        let Some(in_form) = raw.transform(space.form_ts) else {
            return Err(format!("{label} overflows SVG form coordinate space"));
        };
        check_svg_rect_bounds(in_form, label)?;

        if space.track_bbox {
            self.expand_content_bbox(in_form, label)?;
        }
        Ok(())
    }

    fn check_tree(&mut self, tree: &usvg::Tree, space: SvgLocalSpace) -> Result<(), String> {
        let tree_w = tree.size().width();
        let tree_h = tree.size().height();
        check_svg_extent(tree_w, "SVG viewBox width")?;
        check_svg_extent(tree_h, "SVG viewBox height")?;
        self.check_ltrb([0.0, 0.0, tree_w, tree_h], space, "SVG viewBox")?;
        self.check_group(tree.root(), space)
    }

    fn check_clip_path(
        &mut self,
        clip_path: &usvg::ClipPath,
        parent_space: SvgLocalSpace,
    ) -> Result<(), String> {
        if let Some(nested) = clip_path.clip_path() {
            self.check_clip_path(nested, parent_space)?;
        }
        check_svg_transform(clip_path.transform(), "SVG clipPath transform")?;
        let clip_ts = parent_space.form_ts.pre_concat(clip_path.transform());
        check_svg_transform(clip_ts, "SVG composed clipPath transform")?;
        self.check_group(
            clip_path.root(),
            parent_space.with_form_ts(clip_ts).detached(),
        )
    }

    fn check_mask(&mut self, mask: &usvg::Mask, space: SvgLocalSpace) -> Result<(), String> {
        let detached = space.detached();
        if let Some(nested) = mask.mask() {
            self.check_mask(nested, detached)?;
        }
        let rect = mask.rect();
        check_svg_extent(rect.width(), "SVG mask width")?;
        check_svg_extent(rect.height(), "SVG mask height")?;
        self.check_ltrb(
            [rect.left(), rect.top(), rect.right(), rect.bottom()],
            detached,
            "SVG mask rect",
        )?;
        self.check_group(mask.root(), detached)
    }

    fn check_gradient_spread(
        &self,
        spread_method: usvg::SpreadMethod,
        grad_ts: usvg::Transform,
        local_bbox: usvg::Rect,
        abs_bbox: usvg::Rect,
        label: &str,
    ) -> Result<(), String> {
        match spread_method {
            usvg::SpreadMethod::Pad => Ok(()),
            usvg::SpreadMethod::Reflect | usvg::SpreadMethod::Repeat => {
                let Some(inv) = grad_ts.invert() else {
                    return Err(format!(
                        "{label} has non-invertible transform for repeating/reflecting gradient"
                    ));
                };
                check_svg_transform(inv, &format!("{label} inverse transform"))?;
                for (bbox_name, bbox) in [("local", local_bbox), ("abs", abs_bbox)] {
                    let Some(inv_bb) =
                        usvg::Rect::from_ltrb(bbox.left(), bbox.top(), bbox.right(), bbox.bottom())
                            .and_then(|r| r.transform(inv))
                    else {
                        return Err(format!(
                            "{label} inverse-transformed {bbox_name} bbox overflows SVG coordinate space"
                        ));
                    };
                    check_svg_rect_bounds(
                        inv_bb,
                        &format!("{label} inverse-transformed {bbox_name} bbox"),
                    )?;
                }
                Ok(())
            }
        }
    }

    fn check_paint(
        &mut self,
        paint: &usvg::Paint,
        local_bbox: usvg::Rect,
        abs_bbox: usvg::Rect,
    ) -> Result<(), String> {
        match paint {
            usvg::Paint::Color(_) => Ok(()),
            usvg::Paint::LinearGradient(lg) => {
                check_svg_coord(lg.x1(), "SVG linearGradient x1")?;
                check_svg_coord(lg.y1(), "SVG linearGradient y1")?;
                check_svg_coord(lg.x2(), "SVG linearGradient x2")?;
                check_svg_coord(lg.y2(), "SVG linearGradient y2")?;
                check_svg_transform(lg.transform(), "SVG linearGradient transform")?;
                self.check_gradient_spread(
                    lg.spread_method(),
                    lg.transform(),
                    local_bbox,
                    abs_bbox,
                    "SVG linearGradient",
                )
            }
            usvg::Paint::RadialGradient(rg) => {
                check_svg_coord(rg.cx(), "SVG radialGradient cx")?;
                check_svg_coord(rg.cy(), "SVG radialGradient cy")?;
                check_svg_coord(rg.r().get(), "SVG radialGradient r")?;
                check_svg_coord(rg.fx(), "SVG radialGradient fx")?;
                check_svg_coord(rg.fy(), "SVG radialGradient fy")?;
                check_svg_coord(rg.fr().get(), "SVG radialGradient fr")?;
                check_svg_transform(rg.transform(), "SVG radialGradient transform")?;
                self.check_gradient_spread(
                    rg.spread_method(),
                    rg.transform(),
                    local_bbox,
                    abs_bbox,
                    "SVG radialGradient",
                )
            }
            usvg::Paint::Pattern(pat) => {
                // `krilla-svg` renders `pat.root()` into its own tiling stream in pattern-local
                // coordinates and applies `pat.transform() * translate(rect.x, rect.y)` on the tile.
                let pattern_local = SvgLocalSpace::detached_identity();
                check_svg_transform(pat.transform(), "SVG pattern transform")?;
                let rect = pat.rect();
                check_svg_extent(rect.width(), "SVG pattern width")?;
                check_svg_extent(rect.height(), "SVG pattern height")?;
                self.check_ltrb(
                    [rect.left(), rect.top(), rect.right(), rect.bottom()],
                    pattern_local,
                    "SVG pattern rect",
                )?;
                let composed_pat_ts = pat
                    .transform()
                    .pre_concat(usvg::Transform::from_translate(rect.x(), rect.y()));
                check_svg_transform(composed_pat_ts, "SVG composed pattern transform")?;
                self.check_group(pat.root(), pattern_local)
            }
        }
    }

    fn check_path(&mut self, path: &usvg::Path, space: SvgLocalSpace) -> Result<(), String> {
        check_svg_transform(path.abs_transform(), "SVG path abs_transform")?;
        let data_bb = path.data().bounds();
        let path_form_ts = space.form_ts.pre_concat(path.abs_transform());
        self.check_ltrb(
            [
                data_bb.left(),
                data_bb.top(),
                data_bb.right(),
                data_bb.bottom(),
            ],
            space.with_form_ts(path_form_ts).detached(),
            "SVG path data bounds",
        )?;

        let local_bb = path.bounding_box();
        let abs_bb = path.abs_bounding_box();
        self.check_ltrb(
            [abs_bb.left(), abs_bb.top(), abs_bb.right(), abs_bb.bottom()],
            space,
            "SVG path bounding box",
        )?;

        let stroke_bb = path.abs_stroke_bounding_box();
        self.check_ltrb(
            [
                stroke_bb.left(),
                stroke_bb.top(),
                stroke_bb.right(),
                stroke_bb.bottom(),
            ],
            space,
            "SVG path stroke bounding box",
        )?;

        if let Some(fill) = path.fill() {
            self.check_paint(fill.paint(), local_bb, abs_bb)?;
        }
        if let Some(stroke) = path.stroke() {
            check_svg_coord(stroke.width().get(), "SVG stroke width")?;
            self.check_paint(stroke.paint(), local_bb, abs_bb)?;
        }
        Ok(())
    }

    fn check_group(&mut self, group: &usvg::Group, space: SvgLocalSpace) -> Result<(), String> {
        if !group.filters().is_empty() {
            return Err(
                "SVG `<filter>` elements are not supported; omit filters or rasterize filtered artwork to PNG/WebP".to_owned(),
            );
        }

        check_svg_transform(group.transform(), "SVG group transform")?;
        check_svg_transform(group.abs_transform(), "SVG group abs_transform")?;

        let layer_bb = group.abs_layer_bounding_box();
        self.check_ltrb(
            [
                layer_bb.left(),
                layer_bb.top(),
                layer_bb.right(),
                layer_bb.bottom(),
            ],
            space,
            "SVG group layer bounding box",
        )?;

        let abs_bb = group.abs_bounding_box();
        self.check_ltrb(
            [abs_bb.left(), abs_bb.top(), abs_bb.right(), abs_bb.bottom()],
            space,
            "SVG group bounding box",
        )?;

        let stroke_bb = group.abs_stroke_bounding_box();
        self.check_ltrb(
            [
                stroke_bb.left(),
                stroke_bb.top(),
                stroke_bb.right(),
                stroke_bb.bottom(),
            ],
            space,
            "SVG group stroke bounding box",
        )?;

        if let Some(clip_path) = group.clip_path() {
            let clip_parent_ts = space.form_ts.pre_concat(group.abs_transform());
            self.check_clip_path(clip_path, space.with_form_ts(clip_parent_ts).detached())?;
        }
        if let Some(mask) = group.mask() {
            self.check_mask(mask, space)?;
        }

        for child in group.children() {
            match child {
                usvg::Node::Group(g) => self.check_group(g, space)?,
                usvg::Node::Path(path) => self.check_path(path, space)?,
                usvg::Node::Image(img) => {
                    check_svg_transform(img.abs_transform(), "SVG image abs_transform")?;
                    check_svg_extent(img.size().width(), "SVG image width")?;
                    check_svg_extent(img.size().height(), "SVG image height")?;
                    let bb = img.abs_bounding_box();
                    self.check_ltrb(
                        [bb.left(), bb.top(), bb.right(), bb.bottom()],
                        space,
                        "SVG image bounding box",
                    )?;
                    match img.kind() {
                        usvg::ImageKind::JPEG(_)
                        | usvg::ImageKind::PNG(_)
                        | usvg::ImageKind::GIF(_)
                        | usvg::ImageKind::WEBP(_) => {}
                        usvg::ImageKind::SVG(sub_tree) => {
                            let nested_form_ts = space.form_ts.pre_concat(img.abs_transform());
                            check_svg_transform(nested_form_ts, "SVG nested image transform")?;
                            self.check_tree(sub_tree, space.with_form_ts(nested_form_ts))?;
                        }
                    }
                }
                usvg::Node::Text(text) => {
                    check_svg_transform(text.abs_transform(), "SVG text abs_transform")?;
                    let local_bb = text.bounding_box();
                    let abs_bb = text.abs_bounding_box();
                    self.check_ltrb(
                        [abs_bb.left(), abs_bb.top(), abs_bb.right(), abs_bb.bottom()],
                        space,
                        "SVG text bounding box",
                    )?;
                    let sbb = text.abs_stroke_bounding_box();
                    self.check_ltrb(
                        [sbb.left(), sbb.top(), sbb.right(), sbb.bottom()],
                        space,
                        "SVG text stroke bounding box",
                    )?;
                    for span in text.layouted() {
                        if let Some(fill) = &span.fill {
                            self.check_paint(fill.paint(), local_bb, abs_bb)?;
                        }
                        if let Some(stroke) = &span.stroke {
                            check_svg_coord(stroke.width().get(), "SVG text stroke width")?;
                            self.check_paint(stroke.paint(), local_bb, abs_bb)?;
                        }
                        for dec in [
                            span.underline.as_ref(),
                            span.overline.as_ref(),
                            span.line_through.as_ref(),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            self.check_path(dec, space)?;
                        }
                    }
                    self.check_group(text.flattened(), space)?;
                }
            }
        }
        Ok(())
    }
}

fn validate_svg_tree_intrinsic(tree: &usvg::Tree) -> Result<[f32; 4], String> {
    let tree_w = tree.size().width();
    let tree_h = tree.size().height();
    check_svg_extent(tree_w, "SVG viewBox width")?;
    check_svg_extent(tree_h, "SVG viewBox height")?;
    let Some(viewbox_rect) = usvg::Rect::from_xywh(0.0, 0.0, tree_w, tree_h) else {
        return Err(format!(
            "SVG viewBox ({tree_w} x {tree_h}) overflows SVG coordinate space"
        ));
    };
    let mut validator = SvgIntrinsicValidator::new(viewbox_rect);
    validator.check_group(tree.root(), SvgLocalSpace::root())?;
    let bb = validator.content_bbox;
    Ok([bb.left(), bb.top(), bb.right(), bb.bottom()])
}

/// Renderable SVG element kind exposed by `index_svg_elements`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum IndexedSvgElementKind {
    Group,
    Path,
    Text,
    Image,
}

/// Uniquely named renderable SVG element in deterministic pre-order.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IndexedSvgElement<'a> {
    pub id: &'a str,
    pub kind: IndexedSvgElementKind,
    pub node: &'a usvg::Node,
    pub parent_id: Option<&'a str>,
}

/// Complete deterministic pre-order index of addressable SVG elements and duplicate IDs.
#[derive(Debug, Clone)]
pub(crate) struct IndexedSvgElements<'a> {
    pub elements: Vec<IndexedSvgElement<'a>>,
    pub duplicate_ids: Vec<&'a str>,
}

/// Returns `true` when `group` is a `usvg 0.47` wrapper generated for an `<image>` element
/// (either direct `[Node::Image]` with empty id, or `preserveAspectRatio="... slice"` 2-level
/// `clip_path` + anonymous transform `Group` wrapping an anonymous `Node::Image`).
pub(crate) fn is_svg_image_wrapper_group(group: &usvg::Group) -> bool {
    match group.children() {
        [usvg::Node::Image(img)] => img.id().is_empty(),
        [usvg::Node::Group(inner)] if group.clip_path().is_some() && inner.id().is_empty() => {
            matches!(inner.children(), [usvg::Node::Image(img)] if img.id().is_empty())
        }
        _ => false,
    }
}

fn count_svg_element_ids<'a>(group: &'a usvg::Group, counts: &mut IndexMap<&'a str, usize>) {
    for child in group.children() {
        let id = child.id();
        if !id.is_empty() {
            *counts.entry(id).or_insert(0) += 1;
        }
        if let usvg::Node::Group(g) = child
            && !(!id.is_empty() && is_svg_image_wrapper_group(g))
        {
            count_svg_element_ids(g, counts);
        }
    }
}

fn collect_svg_elements<'a>(
    group: &'a usvg::Group,
    counts: &IndexMap<&'a str, usize>,
    nearest_unique_ancestor: Option<&'a str>,
    elements: &mut Vec<IndexedSvgElement<'a>>,
    duplicates: &mut IndexSet<&'a str>,
) {
    for child in group.children() {
        let id = child.id();
        match child {
            usvg::Node::Group(g) => {
                if !id.is_empty() && is_svg_image_wrapper_group(g) {
                    if counts.get(id).copied().unwrap_or(0) == 1 {
                        elements.push(IndexedSvgElement {
                            id,
                            kind: IndexedSvgElementKind::Image,
                            node: child,
                            parent_id: nearest_unique_ancestor,
                        });
                    } else {
                        duplicates.insert(id);
                    }
                    continue;
                }

                let child_ancestor = if id.is_empty() {
                    nearest_unique_ancestor
                } else if counts.get(id).copied().unwrap_or(0) == 1 {
                    elements.push(IndexedSvgElement {
                        id,
                        kind: IndexedSvgElementKind::Group,
                        node: child,
                        parent_id: nearest_unique_ancestor,
                    });
                    Some(id)
                } else {
                    duplicates.insert(id);
                    nearest_unique_ancestor
                };
                collect_svg_elements(g, counts, child_ancestor, elements, duplicates);
            }
            usvg::Node::Path(_) => {
                if !id.is_empty() {
                    if counts.get(id).copied().unwrap_or(0) == 1 {
                        elements.push(IndexedSvgElement {
                            id,
                            kind: IndexedSvgElementKind::Path,
                            node: child,
                            parent_id: nearest_unique_ancestor,
                        });
                    } else {
                        duplicates.insert(id);
                    }
                }
            }
            usvg::Node::Text(_) => {
                if !id.is_empty() {
                    if counts.get(id).copied().unwrap_or(0) == 1 {
                        elements.push(IndexedSvgElement {
                            id,
                            kind: IndexedSvgElementKind::Text,
                            node: child,
                            parent_id: nearest_unique_ancestor,
                        });
                    } else {
                        duplicates.insert(id);
                    }
                }
            }
            usvg::Node::Image(_) => {
                if !id.is_empty() {
                    if counts.get(id).copied().unwrap_or(0) == 1 {
                        elements.push(IndexedSvgElement {
                            id,
                            kind: IndexedSvgElementKind::Image,
                            node: child,
                            parent_id: nearest_unique_ancestor,
                        });
                    } else {
                        duplicates.insert(id);
                    }
                }
            }
        }
    }
}

/// Deterministically indexes renderable uniquely-named SVG elements in pre-order and collects
/// deduplicated duplicate IDs in first-seen order without descending into `Text::flattened()`,
/// `<defs>`, `<clipPath>`, `<mask>`, or `<pattern>`.
pub(crate) fn index_svg_elements(tree: &usvg::Tree) -> IndexedSvgElements<'_> {
    let mut counts: IndexMap<&str, usize> = IndexMap::new();
    count_svg_element_ids(tree.root(), &mut counts);

    let mut elements = Vec::new();
    let mut duplicates: IndexSet<&str> = IndexSet::new();
    collect_svg_elements(tree.root(), &counts, None, &mut elements, &mut duplicates);

    IndexedSvgElements {
        elements,
        duplicate_ids: duplicates.into_iter().collect(),
    }
}

/// Maps `node.abs_stroke_bounding_box()` through `svg_to_page = T(dx, dy) * S(dw / tree_w, dh / tree_h)`
/// and clips against the image viewport (`slot_rect` for `Cover`, `draw_rect` for `Contain | Fill`),
/// returning `Rect::ZERO` when empty or completely clipped outside the viewport.
pub(crate) fn svg_element_page_rect(
    tree: &usvg::Tree,
    node: &usvg::Node,
    fit: ImageFit,
    slot_rect: Rect,
    draw_rect: Rect,
) -> Rect {
    let tree_w = f64::from(tree.size().width());
    let tree_h = f64::from(tree.size().height());
    let dx = f64::from(draw_rect.x().get());
    let dy = f64::from(draw_rect.y().get());
    let dw = f64::from(draw_rect.width().get());
    let dh = f64::from(draw_rect.height().get());
    if !tree_w.is_finite()
        || !tree_h.is_finite()
        || tree_w <= 0.0
        || tree_h <= 0.0
        || !dx.is_finite()
        || !dy.is_finite()
        || !dw.is_finite()
        || !dh.is_finite()
        || dw <= 0.0
        || dh <= 0.0
    {
        return Rect::ZERO;
    }

    let bbox = node.abs_stroke_bounding_box();
    let bl = f64::from(bbox.left());
    let bt = f64::from(bbox.top());
    let br = f64::from(bbox.right());
    let bb = f64::from(bbox.bottom());
    if !bl.is_finite()
        || !bt.is_finite()
        || !br.is_finite()
        || !bb.is_finite()
        || br <= bl
        || bb <= bt
    {
        return Rect::ZERO;
    }

    let sx = dw / tree_w;
    let sy = dh / tree_h;
    let px0 = dx + bl * sx;
    let py0 = dy + bt * sy;
    let px1 = dx + br * sx;
    let py1 = dy + bb * sy;

    let clip = match fit {
        ImageFit::Cover => slot_rect,
        ImageFit::Contain | ImageFit::Fill => draw_rect,
    };
    let cx0 = f64::from(clip.x().get());
    let cy0 = f64::from(clip.y().get());
    let cx1 = cx0 + f64::from(clip.width().get());
    let cy1 = cy0 + f64::from(clip.height().get());

    let ix0 = px0.max(cx0);
    let iy0 = py0.max(cy0);
    let ix1 = px1.min(cx1);
    let iy1 = py1.min(cy1);

    let iw = ix1 - ix0;
    let ih = iy1 - iy0;
    if !ix0.is_finite()
        || !iy0.is_finite()
        || !iw.is_finite()
        || !ih.is_finite()
        || iw <= 0.0
        || ih <= 0.0
    {
        return Rect::ZERO;
    }

    let (Ok(x), Ok(y), Ok(w), Ok(h)) = (
        Pt::new("x", ix0 as f32),
        Pt::new("y", iy0 as f32),
        Pt::non_negative("width", iw as f32),
        Pt::non_negative("height", ih as f32),
    ) else {
        return Rect::ZERO;
    };
    if !w.is_positive() || !h.is_positive() {
        return Rect::ZERO;
    }
    Rect::new(x, y, w, h).unwrap_or(Rect::ZERO)
}

#[cfg(test)]
mod tests {
    use f10_fonts::DEFAULT_LATIN_FONTS;

    use crate::fonts::FontSet;
    use crate::images::svg::decode_svg;
    use crate::images::{
        DecodedImagePayload, ImageBytes, extract_plain_svg_bytes, svg_requires_raster_fallback,
    };
    use crate::test_support::image_fixtures::{
        encode_base64, make_png_rgb, make_svgz, make_webp_rgb,
    };

    fn latin_fonts() -> FontSet {
        let mut fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }
        fonts
    }

    fn decode_tree(svg: &[u8], fonts: &FontSet) -> std::sync::Arc<usvg::Tree> {
        let decoded = decode_svg(&ImageBytes::from(svg.to_vec()), fonts).unwrap();
        match decoded.payload {
            DecodedImagePayload::Svg { tree, .. } => tree,
            DecodedImagePayload::Raster { .. } => panic!("expected SVG payload"),
        }
    }

    #[test]
    fn svg_requires_raster_fallback_detects_text_webp_and_nested_svg_in_all_tree_positions() {
        let fonts = latin_fonts();
        let png_b64 = encode_base64(&make_png_rgb(4, 4));
        let webp_b64 = encode_base64(&make_webp_rgb(4, 4));

        // Pure vector SVGs (paths, gradients, pattern with path, mask with path, clipPath with
        // path, embedded PNG) must NOT require raster fallback.
        let nested_pure = encode_base64(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><circle cx="10" cy="10" r="8" fill="#0d9488"/></svg>"##,
        );
        let pure_svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80">
                <defs>
                    <pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="5" height="5" fill="#2563eb"/></pattern>
                    <mask id="m"><rect width="80" height="80" fill="white"/></mask>
                    <clipPath id="c"><circle cx="40" cy="40" r="35"/></clipPath>
                </defs>
                <g mask="url(#m)" clip-path="url(#c)">
                    <rect width="80" height="80" fill="url(#p)"/>
                    <image width="10" height="10" href="data:image/png;base64,{png_b64}"/>
                </g>
            </svg>"##
        );
        assert!(
            !svg_requires_raster_fallback(&decode_tree(pure_svg.as_bytes(), &fonts)),
            "pure-vector SVG with embedded PNG must stay vector"
        );

        // Nested `data:image/svg+xml` (even when pure-vector) requires raster fallback because
        // PowerPoint desktop's native SVG renderer drops nested SVG data URIs.
        let nested_svg_cases: [(&str, String); 4] = [
            (
                "direct_nested_pure_svg",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/svg+xml;base64,{nested_pure}"/></svg>"##
                ),
            ),
            (
                "nested_pure_svg_in_mask",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><mask id="m"><image width="40" height="40" href="data:image/svg+xml;base64,{nested_pure}"/></mask></defs><rect width="40" height="40" fill="#2563eb" mask="url(#m)"/></svg>"##
                ),
            ),
            (
                "nested_pure_svg_in_pattern_fill",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse"><image width="20" height="20" href="data:image/svg+xml;base64,{nested_pure}"/></pattern></defs><rect width="40" height="40" fill="url(#p)"/></svg>"##
                ),
            ),
            (
                "nested_pure_svg_in_pattern_stroke",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse"><image width="20" height="20" href="data:image/svg+xml;base64,{nested_pure}"/></pattern></defs><rect x="2" y="2" width="36" height="36" fill="none" stroke="url(#p)" stroke-width="4"/></svg>"##
                ),
            ),
        ];
        for (label, svg) in nested_svg_cases {
            assert!(
                svg_requires_raster_fallback(&decode_tree(svg.as_bytes(), &fonts)),
                "expected raster fallback for {label}"
            );
        }

        // `<text>` in every position: direct, mask, nested mask, clipPath, nested clipPath,
        // pattern fill, pattern stroke, and nested `data:image/svg+xml`.
        let nested_text = encode_base64(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><text x="2" y="14" font-family="Instrument Sans" font-size="12" fill="#111827">Hi</text></svg>"##,
        );
        let text_cases: [(&str, String); 8] = [
            (
                "direct_text",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><text x="4" y="14" font-family="Instrument Sans" font-size="12" fill="#111827">A</text></svg>"##.to_owned(),
            ),
            (
                "text_in_mask",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><defs><mask id="m"><text x="4" y="14" font-family="Instrument Sans" font-size="12" fill="white">M</text></mask></defs><rect width="60" height="20" fill="#2563eb" mask="url(#m)"/></svg>"##.to_owned(),
            ),
            (
                "text_in_nested_mask",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><defs><mask id="m2"><text x="4" y="14" font-family="Instrument Sans" font-size="12" fill="white">N</text></mask><mask id="m1" mask="url(#m2)"><rect width="60" height="20" fill="white"/></mask></defs><rect width="60" height="20" fill="#2563eb" mask="url(#m1)"/></svg>"##.to_owned(),
            ),
            (
                "text_in_clip_path",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><defs><clipPath id="c"><text x="4" y="14" font-family="Instrument Sans" font-size="12">C</text></clipPath></defs><rect width="60" height="20" fill="#2563eb" clip-path="url(#c)"/></svg>"##.to_owned(),
            ),
            (
                "text_in_nested_clip_path",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><defs><clipPath id="c2"><text x="4" y="14" font-family="Instrument Sans" font-size="12">K</text></clipPath><clipPath id="c1" clip-path="url(#c2)"><rect width="60" height="20"/></clipPath></defs><rect width="60" height="20" fill="#2563eb" clip-path="url(#c1)"/></svg>"##.to_owned(),
            ),
            (
                "text_in_pattern_fill",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><defs><pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse"><text x="2" y="14" font-family="Instrument Sans" font-size="12" fill="#111827">P</text></pattern></defs><rect width="60" height="20" fill="url(#p)"/></svg>"##.to_owned(),
            ),
            (
                "text_in_pattern_stroke",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><defs><pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse"><text x="2" y="14" font-family="Instrument Sans" font-size="12" fill="#111827">S</text></pattern></defs><rect x="2" y="2" width="56" height="16" fill="none" stroke="url(#p)" stroke-width="4"/></svg>"##.to_owned(),
            ),
            (
                "text_in_nested_svg",
                format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><image width="60" height="20" href="data:image/svg+xml;base64,{nested_text}"/></svg>"##),
            ),
        ];
        for (label, svg) in text_cases {
            assert!(
                svg_requires_raster_fallback(&decode_tree(svg.as_bytes(), &fonts)),
                "expected raster fallback for {label}"
            );
        }

        // `data:image/webp` in direct child, mask, pattern fill, pattern stroke, and nested SVG.
        let nested_webp = encode_base64(
            format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><image width="20" height="20" href="data:image/webp;base64,{webp_b64}"/></svg>"##).as_bytes(),
        );
        let webp_cases: [(&str, String); 5] = [
            (
                "direct_webp",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/webp;base64,{webp_b64}"/></svg>"##
                ),
            ),
            (
                "webp_in_mask",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><mask id="m"><image width="40" height="40" href="data:image/webp;base64,{webp_b64}"/></mask></defs><rect width="40" height="40" fill="#2563eb" mask="url(#m)"/></svg>"##
                ),
            ),
            (
                "webp_in_pattern_fill",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><image width="10" height="10" href="data:image/webp;base64,{webp_b64}"/></pattern></defs><rect width="40" height="40" fill="url(#p)"/></svg>"##
                ),
            ),
            (
                "webp_in_pattern_stroke",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><image width="10" height="10" href="data:image/webp;base64,{webp_b64}"/></pattern></defs><rect x="2" y="2" width="36" height="36" fill="none" stroke="url(#p)" stroke-width="4"/></svg>"##
                ),
            ),
            (
                "webp_in_nested_svg",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/svg+xml;base64,{nested_webp}"/></svg>"##
                ),
            ),
        ];
        for (label, svg) in webp_cases {
            assert!(
                svg_requires_raster_fallback(&decode_tree(svg.as_bytes(), &fonts)),
                "expected raster fallback for {label}"
            );
        }
    }

    #[test]
    fn extract_plain_svg_bytes_handles_bom_svgz_and_errors() {
        use std::borrow::Cow;

        let plain = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"##;
        let plain_out = extract_plain_svg_bytes(plain.as_bytes()).unwrap();
        assert!(matches!(plain_out, Cow::Borrowed(_)));
        assert_eq!(plain_out.as_ref(), plain.as_bytes());
        assert!(std::ptr::eq(plain_out.as_ref().as_ptr(), plain.as_ptr()));

        let mut with_bom = b"\xEF\xBB\xBF".to_vec();
        with_bom.extend_from_slice(plain.as_bytes());
        let bom_out = extract_plain_svg_bytes(&with_bom).unwrap();
        assert!(matches!(bom_out, Cow::Borrowed(_)));
        assert_eq!(bom_out.as_ref(), plain.as_bytes());
        assert!(std::ptr::eq(
            bom_out.as_ref().as_ptr(),
            with_bom[3..].as_ptr()
        ));

        let svgz = make_svgz(plain);
        let svgz_out = extract_plain_svg_bytes(&svgz).unwrap();
        assert!(matches!(svgz_out, Cow::Owned(_)));
        assert_eq!(svgz_out.as_ref(), plain.as_bytes());

        let bom_str = format!("\u{FEFF}{plain}");
        let svgz_bom = make_svgz(&bom_str);
        let svgz_bom_out = extract_plain_svg_bytes(&svgz_bom).unwrap();
        assert!(matches!(svgz_bom_out, Cow::Owned(_)));
        assert_eq!(svgz_bom_out.as_ref(), plain.as_bytes());

        // Error cases: corrupt gzip, non-UTF-8, empty.
        assert!(extract_plain_svg_bytes(&[0x1F, 0x8B, 0x08, 0xFF, 0x00]).is_err());
        assert!(extract_plain_svg_bytes(&[0xFF, 0xFE, 0x80]).is_err());
        assert!(extract_plain_svg_bytes(b"").is_err());
        assert!(extract_plain_svg_bytes(b"\xEF\xBB\xBF").is_err());
    }
}
