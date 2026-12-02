//! Pass 4 SVG placement bounds check and document-wide cached Form XObject emission.

use indexmap::IndexMap;
use krilla::geom::{Rect as KrillaRect, Size as KrillaSize, Transform};
use krilla::graphic::Graphic;
use krilla::surface::Surface;
use krilla_svg::{SurfaceExt as _, SvgSettings};

use crate::compiler::bind::ImageAssetId;
use crate::compiler::emit::pdf::{push_cover_clip, union_page_bbox};
use crate::error::F10Error;
use crate::images::MAX_SVG_COORD;
use crate::spec::ImageFit;

pub(super) struct SvgDrawRequest<'a> {
    pub asset_id: ImageAssetId,
    pub asset_label: &'a str,
    pub tree: &'a usvg::Tree,
    pub has_visible_content: bool,
    pub content_bbox: [f32; 4],
    pub fit: ImageFit,
    pub slot_rect: [f32; 4],
    pub draw_rect: [f32; 4],
    pub offset: (f32, f32),
    pub page_flip: Transform,
    pub page_bbox: KrillaRect,
}

pub(super) fn paint_svg_image(
    surface: &mut Surface<'_>,
    svg_graphics: &mut IndexMap<ImageAssetId, Option<Graphic>>,
    req: SvgDrawRequest<'_>,
) -> Result<KrillaRect, F10Error> {
    if !req.has_visible_content {
        return Ok(req.page_bbox);
    }

    let [rx, ry, rw, rh] = req.slot_rect;
    let [dx, dy, dw, dh] = req.draw_rect;
    let label = req.asset_label;

    check_placement_coord(dx, label, "draw x")?;
    check_placement_coord(dy, label, "draw y")?;
    check_placement_coord(dw, label, "draw width")?;
    check_placement_coord(dh, label, "draw height")?;

    let tree_w = req.tree.size().width();
    let tree_h = req.tree.size().height();
    let sx = dw / tree_w;
    let sy = dh / tree_h;
    if !sx.is_finite()
        || !sy.is_finite()
        || sx <= 0.0
        || sy <= 0.0
        || sx > MAX_SVG_COORD
        || sy > MAX_SVG_COORD
    {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "{label} SVG scale ({sx}, {sy}) for draw rect ({dw} x {dh}) outside allowed range"
            ),
        });
    }

    let (ox, oy) = req.offset;
    let (bbox_dx, bbox_dy) = if ox == 0.0 && oy == 0.0 {
        (dx, dy)
    } else {
        let odx = dx + ox;
        let ody = dy + oy;
        check_placement_coord(odx, label, "offset draw x")?;
        check_placement_coord(ody, label, "offset draw y")?;
        (odx, ody)
    };

    let transform = Transform::from_row(sx, 0.0, 0.0, sy, dx, dy);
    let bbox_transform = Transform::from_row(sx, 0.0, 0.0, sy, bbox_dx, bbox_dy);
    let [cl, ct, cr, cb] = req.content_bbox;
    let Some(in_page) =
        KrillaRect::from_ltrb(cl, ct, cr, cb).and_then(|r| r.transform(bbox_transform))
    else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "{label} placed SVG content bounding box overflows PDF coordinate space"
            ),
        });
    };
    check_placement_rect_bounds(in_page, label)?;
    let next_page_bbox = union_page_bbox(req.page_bbox, in_page, req.page_flip, label)?;

    let cached = if let Some(entry) = svg_graphics.get(&req.asset_id) {
        entry.clone()
    } else {
        let built = build_svg_graphic(surface, req.tree, label)?;
        svg_graphics.insert(req.asset_id, built.clone());
        built
    };

    let Some(graphic) = cached else {
        return Ok(req.page_bbox);
    };

    let pushed_clip = push_cover_clip(surface, req.fit, rx, ry, rw, rh)?;
    surface.push_transform(&transform);
    surface.draw_graphic(graphic);
    surface.pop();
    if pushed_clip {
        surface.pop();
    }
    Ok(next_page_bbox)
}

fn check_placement_coord(value: f32, asset_label: &str, field: &str) -> Result<(), F10Error> {
    if !value.is_finite() || value.abs() > MAX_SVG_COORD {
        return Err(F10Error::PdfEmitFailed {
            reason: format!(
                "{asset_label} {field} ({value}) exceeds SVG coordinate limit (±{MAX_SVG_COORD})"
            ),
        });
    }
    Ok(())
}

fn check_placement_rect_bounds(rect: KrillaRect, asset_label: &str) -> Result<(), F10Error> {
    check_placement_coord(rect.left(), asset_label, "placed SVG bbox left")?;
    check_placement_coord(rect.top(), asset_label, "placed SVG bbox top")?;
    check_placement_coord(rect.right(), asset_label, "placed SVG bbox right")?;
    check_placement_coord(rect.bottom(), asset_label, "placed SVG bbox bottom")?;
    check_placement_coord(rect.width(), asset_label, "placed SVG bbox width")?;
    check_placement_coord(rect.height(), asset_label, "placed SVG bbox height")?;
    Ok(())
}

fn build_svg_graphic(
    surface: &mut Surface<'_>,
    tree: &usvg::Tree,
    asset_label: &str,
) -> Result<Option<Graphic>, F10Error> {
    let tree_w = tree.size().width();
    let tree_h = tree.size().height();
    let Some(svg_size) = KrillaSize::from_wh(tree_w, tree_h) else {
        return Err(F10Error::PdfEmitFailed {
            reason: format!("{asset_label} has invalid SVG size ({tree_w} x {tree_h})"),
        });
    };

    let mut stream_builder = surface.stream_builder();
    let drew = {
        let mut sub_surface = stream_builder.surface();
        let ok = sub_surface
            .draw_svg(tree, svg_size, SvgSettings::default())
            .is_some();
        sub_surface.finish();
        ok
    };
    let stream = stream_builder.finish();
    if !drew {
        return Ok(None);
    }
    Ok(Some(Graphic::new(stream, true)))
}
