//! Hermetic Pass 2 SVG/SVGZ decoding, embedded `data:` URI validation, and vector-only intrinsic bounds checks.

use std::sync::{Arc, Mutex};

use crate::fonts::FontSet;
use crate::images::{
    DecodedImage, DecodedImagePayload, ImageBytes, ImageFormat, decode_jpeg, decode_png,
    decode_webp, detect_image_format,
};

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
        payload: DecodedImagePayload::Svg {
            tree: Arc::new(tree),
            has_visible_content,
            content_bbox,
            #[cfg(test)]
            raw_bytes: data.clone(),
        },
    })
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
