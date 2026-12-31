//! Shared backend-neutral Pass 4 emission helpers reused by PDF, PPTX, and raster emitters.

use std::f32::consts::SQRT_2;

use crate::compiler::bind::table::{BoundTable, BoundTableBorder};
use crate::compiler::bind::{
    BoundDocument, BoundFill, BoundGradientStop, BoundListItem, BoundStrokeSide,
};
use crate::compiler::ingest::ValidatedGradientPoint;
use crate::compiler::layout::LaidOutDocument;
use crate::compiler::layout::table::LaidOutTable;
use crate::error::{EmitTarget, F10Error};
use crate::fonts::FontSet;
use crate::geometry::Point;
use crate::id::NodeId;
use crate::images::ExifOrientation;
use crate::spec::{ArrowDimensions, ArrowHead, PageId, Rgba, StrokeStyle};
use crate::text::TextShaper;

/// Quarter-circle cubic Bézier control-point ratio: `4 * (sqrt(2) - 1) / 3`.
pub(super) const KAPPA: f32 = 4.0 * (SQRT_2 - 1.0) / 3.0;

/// Minimum remaining arc length in `pt` emitted as a trailing segment (suppresses rogue miter spikes).
pub(super) const STUB_EPS_PT: f64 = 1e-6;

/// Lazily initialized or borrowed `TextShaper` shared across chart emission passes.
pub(super) enum SharedTextShaper<'f, 'b> {
    Borrowed(&'b TextShaper<'f>),
    Lazy(&'b mut Option<TextShaper<'f>>),
}

impl<'f> SharedTextShaper<'f, '_> {
    pub(super) fn get_or_init(&mut self, fonts: &'f FontSet) -> &TextShaper<'f> {
        match self {
            Self::Borrowed(shaper) => shaper,
            Self::Lazy(slot) => slot.get_or_insert_with(|| TextShaper::new(fonts)),
        }
    }

    #[cfg(feature = "pptx")]
    pub(super) fn reborrow(&mut self) -> SharedTextShaper<'f, '_> {
        match self {
            Self::Borrowed(shaper) => SharedTextShaper::Borrowed(shaper),
            Self::Lazy(slot) => SharedTextShaper::Lazy(slot),
        }
    }
}

/// Normalized fill classification shared across PDF and PPTX backends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ClassifiedFill<'a> {
    None,
    Solid(Rgba),
    LinearGradient {
        start: ValidatedGradientPoint,
        end: ValidatedGradientPoint,
        stops: &'a [BoundGradientStop],
    },
}

/// Constructs a backend-specific emission failure error for `target`.
pub(super) fn emit_failed(target: EmitTarget, reason: String) -> F10Error {
    match target {
        EmitTarget::Pdf => F10Error::PdfEmitFailed { reason },
        EmitTarget::Pptx => F10Error::PptxEmitFailed { reason },
        EmitTarget::Raster => F10Error::RasterEmitFailed { reason },
    }
}

/// Backend-neutral EXIF orientation placement transform mapping raw image extent `(raw_w, raw_h)`
/// into destination rect `(dx, dy, dw, dh)` using column-major affine entries `(sx, ky, kx, sy, tx, ty)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ExifTransform {
    pub raw_w: f32,
    pub raw_h: f32,
    pub sx: f32,
    pub ky: f32,
    pub kx: f32,
    pub sy: f32,
    pub tx: f32,
    pub ty: f32,
}

/// Computes the exact EXIF `1..=8` orientation matrix shared across PDF and raster image emitters.
pub(super) fn exif_image_transform(
    orientation: ExifOrientation,
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
) -> ExifTransform {
    match orientation {
        ExifOrientation::Normal => ExifTransform {
            raw_w: dw,
            raw_h: dh,
            sx: 1.0,
            ky: 0.0,
            kx: 0.0,
            sy: 1.0,
            tx: dx,
            ty: dy,
        },
        ExifOrientation::FlipH => ExifTransform {
            raw_w: dw,
            raw_h: dh,
            sx: -1.0,
            ky: 0.0,
            kx: 0.0,
            sy: 1.0,
            tx: dx + dw,
            ty: dy,
        },
        ExifOrientation::Rotate180 => ExifTransform {
            raw_w: dw,
            raw_h: dh,
            sx: -1.0,
            ky: 0.0,
            kx: 0.0,
            sy: -1.0,
            tx: dx + dw,
            ty: dy + dh,
        },
        ExifOrientation::FlipV => ExifTransform {
            raw_w: dw,
            raw_h: dh,
            sx: 1.0,
            ky: 0.0,
            kx: 0.0,
            sy: -1.0,
            tx: dx,
            ty: dy + dh,
        },
        ExifOrientation::Transpose => ExifTransform {
            raw_w: dh,
            raw_h: dw,
            sx: 0.0,
            ky: 1.0,
            kx: 1.0,
            sy: 0.0,
            tx: dx,
            ty: dy,
        },
        ExifOrientation::Rotate90Cw => ExifTransform {
            raw_w: dh,
            raw_h: dw,
            sx: 0.0,
            ky: 1.0,
            kx: -1.0,
            sy: 0.0,
            tx: dx + dw,
            ty: dy,
        },
        ExifOrientation::Transverse => ExifTransform {
            raw_w: dh,
            raw_h: dw,
            sx: 0.0,
            ky: -1.0,
            kx: -1.0,
            sy: 0.0,
            tx: dx + dw,
            ty: dy + dh,
        },
        ExifOrientation::Rotate270Cw => ExifTransform {
            raw_w: dh,
            raw_h: dw,
            sx: 0.0,
            ky: -1.0,
            kx: 1.0,
            sy: 0.0,
            tx: dx,
            ty: dy + dh,
        },
    }
}

/// Computes the canonical `[on, off]` stroke dash array in `pt` for `style` and `weight`.
pub(super) fn stroke_dash_pattern(
    style: StrokeStyle,
    weight: f32,
    target: EmitTarget,
) -> Result<Option<[f32; 2]>, F10Error> {
    match style {
        StrokeStyle::Solid => Ok(None),
        StrokeStyle::Dashed => {
            let on = 4.0 * weight;
            let off = 2.0 * weight;
            if !on.is_finite() || !off.is_finite() {
                return Err(emit_failed(
                    target,
                    format!("dashed stroke pattern overflows f32 for weight {weight}pt"),
                ));
            }
            Ok(Some([on, off]))
        }
        StrokeStyle::Dotted => {
            let off = 2.0 * weight;
            if !off.is_finite() {
                return Err(emit_failed(
                    target,
                    format!("dotted stroke pattern overflows f32 for weight {weight}pt"),
                ));
            }
            Ok(Some([weight, off]))
        }
    }
}

/// Trimmed shaft segment and optional filled triangle arrowheads for a 2-point arrowed segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TrimmedArrowSegment {
    pub shaft: Option<((f32, f32), (f32, f32))>,
    pub start_head: Option<[(f32, f32); 3]>,
    pub end_head: Option<[(f32, f32); 3]>,
}

/// Trimmed polyline shaft vertices and optional filled triangle arrowheads for a multi-point connector.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TrimmedConnectorPolyline {
    pub shaft_points: Vec<(f32, f32)>,
    pub start_head: Option<[(f32, f32); 3]>,
    pub end_head: Option<[(f32, f32); 3]>,
}

/// Computes the 3 triangle vertices `[tip, base_left, base_right]` for an arrowhead in `pt`.
fn triangle_arrowhead_vertices(
    tip: (f64, f64),
    dir: (f64, f64),
    dims: ArrowDimensions,
    target: EmitTarget,
) -> Result<[(f32, f32); 3], F10Error> {
    let (tx, ty) = tip;
    let (dx, dy) = dir;
    let half_w = dims.width * 0.5;
    let bx = tx - dx * dims.length;
    let by = ty - dy * dims.length;
    let px = -dy;
    let py = dx;

    let v0x = tx as f32;
    let v0y = ty as f32;
    let v1x = (bx + px * half_w) as f32;
    let v1y = (by + py * half_w) as f32;
    let v2x = (bx - px * half_w) as f32;
    let v2y = (by - py * half_w) as f32;

    if !v0x.is_finite()
        || !v0y.is_finite()
        || !v1x.is_finite()
        || !v1y.is_finite()
        || !v2x.is_finite()
        || !v2y.is_finite()
    {
        return Err(emit_failed(
            target,
            format!("arrowhead triangle coordinates overflow f32 at tip ({tx}, {ty})"),
        ));
    }

    Ok([(v0x, v0y), (v1x, v1y), (v2x, v2y)])
}

fn resolve_arrowhead_vertices(
    head: ArrowHead,
    tip: (f64, f64),
    dir: (f64, f64),
    weight_f64: f64,
    target: EmitTarget,
) -> Result<Option<[(f32, f32); 3]>, F10Error> {
    match head {
        ArrowHead::None => Ok(None),
        ArrowHead::Triangle => {
            let Some(dims) = head.dimensions(weight_f64) else {
                return Ok(None);
            };
            triangle_arrowhead_vertices(tip, dir, dims, target).map(Some)
        }
    }
}

/// Computes trimmed shaft endpoints and start/end triangle vertices for an arrowed line segment.
pub(super) fn trim_arrowed_segment(
    start: (f32, f32),
    end: (f32, f32),
    weight: f32,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
    target: EmitTarget,
) -> Result<TrimmedArrowSegment, F10Error> {
    let (x1, y1) = start;
    let (x2, y2) = end;
    if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
        return Err(emit_failed(
            target,
            format!("non-finite arrowed segment endpoints ({x1}, {y1}) -> ({x2}, {y2})"),
        ));
    }

    let x1_f64 = f64::from(x1);
    let y1_f64 = f64::from(y1);
    let x2_f64 = f64::from(x2);
    let y2_f64 = f64::from(y2);
    let dx = x2_f64 - x1_f64;
    let dy = y2_f64 - y1_f64;
    let segment_len = dx.hypot(dy);
    if !segment_len.is_finite() {
        return Err(emit_failed(
            target,
            format!("arrowed segment length overflows finite range ({x1}, {y1}) -> ({x2}, {y2})"),
        ));
    }
    if segment_len <= 0.0 {
        return Ok(TrimmedArrowSegment {
            shaft: None,
            start_head: None,
            end_head: None,
        });
    }

    let ux = dx / segment_len;
    let uy = dy / segment_len;
    let weight_f64 = f64::from(weight);
    let start_trim = start_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    let end_trim = end_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    if !start_trim.is_finite() || !end_trim.is_finite() {
        return Err(emit_failed(
            target,
            format!("arrowhead dimensions overflow finite range for weight {weight}pt"),
        ));
    }

    let shaft = if segment_len > start_trim + end_trim {
        let sx1 = (x1_f64 + ux * start_trim) as f32;
        let sy1 = (y1_f64 + uy * start_trim) as f32;
        let sx2 = (x2_f64 - ux * end_trim) as f32;
        let sy2 = (y2_f64 - uy * end_trim) as f32;
        if !sx1.is_finite() || !sy1.is_finite() || !sx2.is_finite() || !sy2.is_finite() {
            return Err(emit_failed(
                target,
                format!(
                    "trimmed arrowed shaft coordinates overflow f32 ({sx1}, {sy1}) -> ({sx2}, {sy2})"
                ),
            ));
        }
        Some(((sx1, sy1), (sx2, sy2)))
    } else {
        None
    };

    let start_head = resolve_arrowhead_vertices(
        start_arrow,
        (x1_f64, y1_f64),
        (-ux, -uy),
        weight_f64,
        target,
    )?;
    let end_head =
        resolve_arrowhead_vertices(end_arrow, (x2_f64, y2_f64), (ux, uy), weight_f64, target)?;

    Ok(TrimmedArrowSegment {
        shaft,
        start_head,
        end_head,
    })
}

/// Computes multi-segment arc-length-trimmed polyline shaft points and start/end triangle
/// vertices for an `f64` connector polyline.
///
/// Arrowhead tips stay anchored to `pts[0]` / `*pts.last()` oriented along the first / last
/// non-degenerate segment (`seg_len > STUB_EPS_PT`) even when terminal legs are shorter than
/// arrowhead length. When `total_len <= start_trim + end_trim + STUB_EPS_PT`, the shaft is
/// omitted while arrowheads remain intact.
pub(super) fn trim_connector_polyline_f64(
    pts: &[(f64, f64)],
    weight: f32,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
    target: EmitTarget,
) -> Result<TrimmedConnectorPolyline, F10Error> {
    for &(x, y) in pts {
        if !x.is_finite() || !y.is_finite() {
            return Err(emit_failed(
                target,
                format!("non-finite diagram connector point ({x}, {y})"),
            ));
        }
    }

    let weight_f64 = f64::from(weight);
    let start_trim = start_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    let end_trim = end_arrow.dimensions(weight_f64).map_or(0.0, |d| d.length);
    let total_trim = start_trim + end_trim;
    if !start_trim.is_finite() || !end_trim.is_finite() || !total_trim.is_finite() {
        return Err(emit_failed(
            target,
            format!("connector arrowhead dimensions overflow finite range for weight {weight}pt"),
        ));
    }

    let (Some(&first_pt), Some(&last_pt)) = (pts.first(), pts.last()) else {
        return Ok(TrimmedConnectorPolyline {
            shaft_points: Vec::new(),
            start_head: None,
            end_head: None,
        });
    };
    if pts.len() < 2 {
        return Ok(TrimmedConnectorPolyline {
            shaft_points: Vec::new(),
            start_head: None,
            end_head: None,
        });
    }

    let mut total_len = 0.0_f64;
    let mut first_dir: Option<(f64, f64)> = None;
    let mut last_dir: Option<(f64, f64)> = None;
    for pair in pts.windows(2) {
        let [a, b] = *pair else {
            continue;
        };
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let seg_len = dx.hypot(dy);
        if !seg_len.is_finite() {
            return Err(emit_failed(
                target,
                "connector segment length overflows finite range".to_owned(),
            ));
        }
        total_len += seg_len;
        if !total_len.is_finite() {
            return Err(emit_failed(
                target,
                "connector total length overflows finite range".to_owned(),
            ));
        }
        if seg_len > STUB_EPS_PT {
            let ux = dx / seg_len;
            let uy = dy / seg_len;
            if first_dir.is_none() {
                first_dir = Some((-ux, -uy));
            }
            last_dir = Some((ux, uy));
        }
    }

    let (Some(start_dir), Some(end_dir)) = (first_dir, last_dir) else {
        return Ok(TrimmedConnectorPolyline {
            shaft_points: Vec::new(),
            start_head: None,
            end_head: None,
        });
    };

    let mut shaft_points: Vec<(f32, f32)> = Vec::new();
    if total_len > total_trim + STUB_EPS_PT {
        let s_lo = start_trim;
        let s_hi = total_len - end_trim;
        shaft_points.reserve(pts.len() + 2);
        let mut acc = 0.0_f64;

        let push_shaft_pt = |out: &mut Vec<(f32, f32)>, pt: (f64, f64)| -> Result<(), F10Error> {
            let xf = pt.0 as f32;
            let yf = pt.1 as f32;
            if !xf.is_finite() || !yf.is_finite() {
                return Err(emit_failed(
                    target,
                    format!("diagram connector shaft coordinate ({xf}, {yf}) overflows f32"),
                ));
            }
            if out.last().is_none_or(|&prev| {
                (f64::from(xf) - f64::from(prev.0)).hypot(f64::from(yf) - f64::from(prev.1))
                    > STUB_EPS_PT
            }) {
                out.push((xf, yf));
            }
            Ok(())
        };

        for pair in pts.windows(2) {
            let [a, b] = *pair else {
                continue;
            };
            let seg_len = (b.0 - a.0).hypot(b.1 - a.1);
            let seg_s0 = acc;
            let seg_s1 = acc + seg_len;
            acc = seg_s1;
            if seg_len <= 0.0 || seg_s1 <= s_lo + 1e-12 || seg_s0 >= s_hi - 1e-12 {
                continue;
            }
            let t0 = if seg_s0 < s_lo {
                ((s_lo - seg_s0) / seg_len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let t1 = if seg_s1 > s_hi {
                ((s_hi - seg_s0) / seg_len).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if t1 <= t0 {
                continue;
            }
            let p_lo = if t0 == 0.0 {
                a
            } else {
                (a.0 + (b.0 - a.0) * t0, a.1 + (b.1 - a.1) * t0)
            };
            let p_hi = if t1 == 1.0 {
                b
            } else {
                (a.0 + (b.0 - a.0) * t1, a.1 + (b.1 - a.1) * t1)
            };
            push_shaft_pt(&mut shaft_points, p_lo)?;
            push_shaft_pt(&mut shaft_points, p_hi)?;
        }
        if shaft_points.len() < 2 {
            shaft_points.clear();
        }
    }

    let start_head =
        resolve_arrowhead_vertices(start_arrow, first_pt, start_dir, weight_f64, target)?;
    let end_head = resolve_arrowhead_vertices(end_arrow, last_pt, end_dir, weight_f64, target)?;

    Ok(TrimmedConnectorPolyline {
        shaft_points,
        start_head,
        end_head,
    })
}

/// Computes trimmed polyline shaft points and start/end triangle vertices for a `diagram` connector polyline.
pub(super) fn trim_connector_polyline(
    render_points: &[Point],
    weight: f32,
    start_arrow: ArrowHead,
    end_arrow: ArrowHead,
    target: EmitTarget,
) -> Result<TrimmedConnectorPolyline, F10Error> {
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(render_points.len());
    for pt in render_points {
        pts.push((f64::from(pt.x.get()), f64::from(pt.y.get())));
    }
    trim_connector_polyline_f64(&pts, weight, start_arrow, end_arrow, target)
}

/// Clamps corner radius to `0..=min(width, height) / 2` (returning `0` on invalid/non-positive inputs).
pub(super) fn clamp_radius(radius: f32, width: f32, height: f32) -> f32 {
    if !radius.is_finite() || radius <= 0.0 || width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    radius.min(width.min(height) * 0.5)
}

/// Returns `true` when a uniform border-box inset stroke collapses the interior to empty (`weight >= min(w, h)`).
pub(super) fn is_degenerate_uniform_stroke(weight: f32, width: f32, height: f32) -> bool {
    let iw = width - weight;
    let ih = height - weight;
    weight >= width || weight >= height || iw <= 0.0 || ih <= 0.0
}

/// Classifies a `BoundFill` for a rectangle of size `(width, height)`, collapsing empty, 1-stop,
/// and zero-length gradients identically across backends.
pub(super) fn classify_fill<'a>(
    fill: &'a BoundFill,
    width: f32,
    height: f32,
) -> ClassifiedFill<'a> {
    match fill {
        BoundFill::Solid(rgba) => ClassifiedFill::Solid(*rgba),
        BoundFill::LinearGradient { start, end, stops } => match stops.as_slice() {
            [] => ClassifiedFill::None,
            [single] => ClassifiedFill::Solid(single.color),
            _ => {
                let dx = (end.x - start.x) * width;
                let dy = (end.y - start.y) * height;
                if !dx.is_finite() || !dy.is_finite() {
                    return ClassifiedFill::None;
                }
                if dx == 0.0 && dy == 0.0 {
                    return stops.last().map_or(ClassifiedFill::None, |stop| {
                        ClassifiedFill::Solid(stop.color)
                    });
                }
                ClassifiedFill::LinearGradient {
                    start: *start,
                    end: *end,
                    stops,
                }
            }
        },
    }
}

/// Flattens a recursive `BoundListItem` tree into DFS pre-order matching `LaidOutList.items`.
pub(super) fn collect_bound_list_items<'a>(
    items: &'a [BoundListItem],
    out: &mut Vec<&'a BoundListItem>,
) {
    for item in items {
        out.push(item);
        collect_bound_list_items(&item.children, out);
    }
}

/// Validates that an internal `#pageId` link points to an in-bounds page carrying the matching `PageId`.
pub(super) fn validate_internal_link_target(
    doc: &BoundDocument,
    target_id: &PageId,
    target_page_index: usize,
    target: EmitTarget,
) -> Result<(), F10Error> {
    let Some(target_page) = doc.pages.get(target_page_index) else {
        return Err(emit_failed(
            target,
            format!(
                "internal link target `#{}` references out-of-range page index {} for {} pages",
                target_id.as_str(),
                target_page_index,
                doc.pages.len()
            ),
        ));
    };
    if target_page.id.as_ref() != Some(target_id) {
        return Err(emit_failed(
            target,
            format!(
                "internal link target `#{}` does not match page {} id {:?}",
                target_id.as_str(),
                target_page_index + 1,
                target_page.id.as_ref().map(PageId::as_str)
            ),
        ));
    }
    Ok(())
}

/// Validates that a document has at least one page and matching bound/laid-out page counts.
pub(super) fn validate_document_pages(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    target: EmitTarget,
) -> Result<(), F10Error> {
    if doc.pages.is_empty() {
        return Err(emit_failed(
            target,
            format!("cannot emit {target} with zero pages"),
        ));
    }
    if doc.pages.len() != layout.pages.len() {
        return Err(emit_failed(
            target,
            format!(
                "bound page count ({}) does not match laid-out page count ({})",
                doc.pages.len(),
                layout.pages.len()
            ),
        ));
    }
    Ok(())
}

/// Resolved stroke side and 1 or 2 finite `f32` centerline coordinates for a `BoundTableBorder` band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TableBorderBandLines {
    pub side: BoundStrokeSide,
    pub first_center: f32,
    pub second_center: Option<f32>,
}

/// Computes the 1 or 2 finite `f32` centerline coordinates for `border` starting at `band_origin_f64`.
pub(super) fn table_border_band_lines(
    band_origin_f64: f64,
    border: BoundTableBorder,
    target: EmitTarget,
) -> Result<TableBorderBandLines, F10Error> {
    let to_center_f32 = |center_f64: f64| -> Result<f32, F10Error> {
        let center = center_f64 as f32;
        if !center.is_finite() {
            return Err(emit_failed(
                target,
                format!("table border center coordinate ({center_f64}) overflows f32"),
            ));
        }
        Ok(center)
    };

    match border {
        BoundTableBorder::Solid { weight, color } => Ok(TableBorderBandLines {
            side: BoundStrokeSide {
                weight,
                color,
                style: StrokeStyle::Solid,
            },
            first_center: to_center_f32(band_origin_f64 + 0.5 * f64::from(weight.get()))?,
            second_center: None,
        }),
        BoundTableBorder::Dashed { weight, color } => Ok(TableBorderBandLines {
            side: BoundStrokeSide {
                weight,
                color,
                style: StrokeStyle::Dashed,
            },
            first_center: to_center_f32(band_origin_f64 + 0.5 * f64::from(weight.get()))?,
            second_center: None,
        }),
        BoundTableBorder::Dotted { weight, color } => Ok(TableBorderBandLines {
            side: BoundStrokeSide {
                weight,
                color,
                style: StrokeStyle::Dotted,
            },
            first_center: to_center_f32(band_origin_f64 + 0.5 * f64::from(weight.get()))?,
            second_center: None,
        }),
        BoundTableBorder::Double { weight, gap, color } => {
            let w_f64 = f64::from(weight.get());
            let g_f64 = f64::from(gap.get());
            Ok(TableBorderBandLines {
                side: BoundStrokeSide {
                    weight,
                    color,
                    style: StrokeStyle::Solid,
                },
                first_center: to_center_f32(band_origin_f64 + 0.5 * w_f64)?,
                second_center: Some(to_center_f32(band_origin_f64 + 1.5 * w_f64 + g_f64)?),
            })
        }
    }
}

/// Validates 1:1 row and per-row cell count parity between `BoundTable` and `LaidOutTable`.
pub(super) fn validate_table_shape(
    node_id: NodeId,
    bound_table: &BoundTable,
    laid_out_table: &LaidOutTable,
    target: EmitTarget,
) -> Result<(), F10Error> {
    if bound_table.rows.len() != laid_out_table.rows.len() {
        return Err(emit_failed(
            target,
            format!(
                "table row count mismatch for node {node_id}: bound has {} rows, layout has {}",
                bound_table.rows.len(),
                laid_out_table.rows.len()
            ),
        ));
    }
    for (row_idx, (bound_row, laid_out_row)) in bound_table
        .rows
        .iter()
        .zip(&laid_out_table.rows)
        .enumerate()
    {
        if bound_row.cells.len() != laid_out_row.cells.len() {
            return Err(emit_failed(
                target,
                format!(
                    "table row {row_idx} cell count mismatch for node {node_id}: bound has {} cells, layout has {}",
                    bound_row.cells.len(),
                    laid_out_row.cells.len()
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::compiler::bind::table::BoundTableBorder;
    use crate::compiler::bind::{BoundFill, BoundGradientStop, BoundListItem, BoundStrokeSide};
    use crate::compiler::emit::common::{
        ClassifiedFill, TableBorderBandLines, clamp_radius, classify_fill,
        collect_bound_list_items, emit_failed, is_degenerate_uniform_stroke,
        table_border_band_lines, trim_connector_polyline, trim_connector_polyline_f64,
    };
    use crate::compiler::ingest::ValidatedGradientPoint;
    use crate::error::{EmitTarget, ErrorCode};
    use crate::geometry::{Point, Pt};
    use crate::spec::{ArrowHead, Rgba, StrokeStyle};

    const RED: Rgba = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    const BLUE: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };

    #[test]
    fn clamp_radius_handles_non_positive_non_finite_and_oversized_radii() {
        assert_eq!(clamp_radius(0.0, 100.0, 40.0), 0.0);
        assert_eq!(clamp_radius(-4.0, 100.0, 40.0), 0.0);
        assert_eq!(clamp_radius(f32::NAN, 100.0, 40.0), 0.0);
        assert_eq!(clamp_radius(f32::INFINITY, 100.0, 40.0), 0.0);
        assert_eq!(clamp_radius(10.0, 0.0, 40.0), 0.0);
        assert_eq!(clamp_radius(10.0, 100.0, 0.0), 0.0);
        assert_eq!(clamp_radius(8.0, 100.0, 40.0), 8.0);
        assert_eq!(clamp_radius(50.0, 100.0, 40.0), 20.0);
    }

    #[test]
    fn degenerate_uniform_stroke_matches_interior_collapse_boundary() {
        assert!(!is_degenerate_uniform_stroke(1.0, 10.0, 10.0));
        assert!(!is_degenerate_uniform_stroke(9.5, 10.0, 10.0));
        assert!(is_degenerate_uniform_stroke(10.0, 10.0, 20.0));
        assert!(is_degenerate_uniform_stroke(12.0, 20.0, 10.0));
        assert!(is_degenerate_uniform_stroke(1.0, 0.0, 10.0));
    }

    #[test]
    fn classify_fill_collapses_empty_single_stop_and_zero_length_gradients() {
        assert_eq!(
            classify_fill(&BoundFill::Solid(RED), 100.0, 50.0),
            ClassifiedFill::Solid(RED)
        );

        let empty_grad = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 0.0 },
            stops: Vec::new(),
        };
        assert_eq!(
            classify_fill(&empty_grad, 100.0, 50.0),
            ClassifiedFill::None
        );

        let single_grad = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 0.0 },
            stops: vec![BoundGradientStop {
                offset: 0.0,
                color: RED,
            }],
        };
        assert_eq!(
            classify_fill(&single_grad, 100.0, 50.0),
            ClassifiedFill::Solid(RED)
        );

        let zero_len_grad = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.5, y: 0.5 },
            end: ValidatedGradientPoint { x: 0.5, y: 0.5 },
            stops: vec![
                BoundGradientStop {
                    offset: 0.0,
                    color: RED,
                },
                BoundGradientStop {
                    offset: 1.0,
                    color: BLUE,
                },
            ],
        };
        assert_eq!(
            classify_fill(&zero_len_grad, 100.0, 50.0),
            ClassifiedFill::Solid(BLUE)
        );

        let multi_grad = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 1.0 },
            stops: vec![
                BoundGradientStop {
                    offset: 0.0,
                    color: RED,
                },
                BoundGradientStop {
                    offset: 1.0,
                    color: BLUE,
                },
            ],
        };
        assert!(matches!(
            classify_fill(&multi_grad, 100.0, 50.0),
            ClassifiedFill::LinearGradient { stops, .. } if stops.len() == 2
        ));
    }

    #[test]
    fn collect_bound_list_items_preserves_dfs_preorder() {
        let leaf = |n: usize| BoundListItem {
            runs: Vec::new(),
            links: Vec::new(),
            children: (0..n)
                .map(|_| BoundListItem {
                    runs: Vec::new(),
                    links: Vec::new(),
                    children: Vec::new(),
                })
                .collect(),
        };
        let tree = vec![leaf(2), leaf(0), leaf(1)];
        let mut flat = Vec::new();
        collect_bound_list_items(&tree, &mut flat);
        assert_eq!(flat.len(), 6);
        assert!(std::ptr::eq(flat[0], &tree[0]));
        assert!(std::ptr::eq(flat[1], &tree[0].children[0]));
        assert!(std::ptr::eq(flat[2], &tree[0].children[1]));
        assert!(std::ptr::eq(flat[3], &tree[1]));
        assert!(std::ptr::eq(flat[4], &tree[2]));
        assert!(std::ptr::eq(flat[5], &tree[2].children[0]));
    }

    #[test]
    fn emit_failed_dispatches_by_target() {
        let pdf = emit_failed(EmitTarget::Pdf, "boom".to_owned());
        assert_eq!(pdf.code(), ErrorCode::PdfEmitFailed);
        assert!(pdf.to_string().contains("PDF emission failed: boom"));

        let pptx = emit_failed(EmitTarget::Pptx, "boom".to_owned());
        assert_eq!(pptx.code(), ErrorCode::PptxEmitFailed);
        assert!(pptx.to_string().contains("PPTX emission failed: boom"));

        let raster = emit_failed(EmitTarget::Raster, "boom".to_owned());
        assert_eq!(raster.code(), ErrorCode::RasterEmitFailed);
        assert!(raster.to_string().contains("raster emission failed: boom"));
    }

    #[test]
    fn table_border_band_lines_computes_single_double_and_overflow_errors() {
        let w = Pt::new("w", 2.0).unwrap();
        let gap = Pt::new("gap", 1.5).unwrap();
        let solid = table_border_band_lines(
            10.0,
            BoundTableBorder::Solid {
                weight: w,
                color: RED,
            },
            EmitTarget::Pdf,
        )
        .unwrap();
        assert_eq!(
            solid,
            TableBorderBandLines {
                side: BoundStrokeSide {
                    weight: w,
                    color: RED,
                    style: StrokeStyle::Solid,
                },
                first_center: 11.0,
                second_center: None,
            }
        );

        let dashed = table_border_band_lines(
            10.0,
            BoundTableBorder::Dashed {
                weight: w,
                color: RED,
            },
            EmitTarget::Pdf,
        )
        .unwrap();
        assert_eq!(dashed.side.style, StrokeStyle::Dashed);
        assert_eq!(dashed.first_center, 11.0);
        assert_eq!(dashed.second_center, None);

        let dotted = table_border_band_lines(
            10.0,
            BoundTableBorder::Dotted {
                weight: w,
                color: BLUE,
            },
            EmitTarget::Raster,
        )
        .unwrap();
        assert_eq!(dotted.side.style, StrokeStyle::Dotted);
        assert_eq!(dotted.first_center, 11.0);
        assert_eq!(dotted.second_center, None);

        let double = table_border_band_lines(
            10.0,
            BoundTableBorder::Double {
                weight: w,
                gap,
                color: BLUE,
            },
            EmitTarget::Raster,
        )
        .unwrap();
        assert_eq!(
            double,
            TableBorderBandLines {
                side: BoundStrokeSide {
                    weight: w,
                    color: BLUE,
                    style: StrokeStyle::Solid,
                },
                first_center: 11.0,
                second_center: Some(14.5),
            }
        );

        let overflow_pdf = table_border_band_lines(
            f64::from(f32::MAX),
            BoundTableBorder::Double {
                weight: Pt::new("w", 1.0e38).unwrap(),
                gap: Pt::new("gap", 1.0e38).unwrap(),
                color: RED,
            },
            EmitTarget::Pdf,
        )
        .unwrap_err();
        assert_eq!(overflow_pdf.code(), ErrorCode::PdfEmitFailed);
        assert!(
            overflow_pdf
                .to_string()
                .contains("table border center coordinate")
                && overflow_pdf.to_string().contains("overflows f32")
        );

        let overflow_raster = table_border_band_lines(
            4.0e38,
            BoundTableBorder::Solid {
                weight: w,
                color: RED,
            },
            EmitTarget::Raster,
        )
        .unwrap_err();
        assert_eq!(overflow_raster.code(), ErrorCode::RasterEmitFailed);
        assert!(
            overflow_raster
                .to_string()
                .contains("table border center coordinate")
                && overflow_raster.to_string().contains("overflows f32")
        );
    }

    #[test]
    fn trim_connector_polyline_handles_multi_segment_stubs_collapse_duplicates_and_errors() {
        let approx =
            |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4;
        let pt_xy = |x: f32, y: f32| Point {
            x: Pt::new("x", x).unwrap(),
            y: Pt::new("y", y).unwrap(),
        };

        // 1. 2-point segment with both arrows (weight 1.0 -> base 2.0 -> arrow length 6.0, width 5.6).
        let two_pt = trim_connector_polyline_f64(
            &[(0.0, 0.0), (20.0, 0.0)],
            1.0,
            ArrowHead::Triangle,
            ArrowHead::Triangle,
            EmitTarget::Pdf,
        )
        .unwrap();
        assert_eq!(two_pt.shaft_points.len(), 2);
        assert!(approx(two_pt.shaft_points[0], (6.0, 0.0)));
        assert!(approx(two_pt.shaft_points[1], (14.0, 0.0)));
        assert!(approx(two_pt.start_head.unwrap()[0], (0.0, 0.0)));
        assert!(approx(two_pt.end_head.unwrap()[0], (20.0, 0.0)));

        // 2. Z-elbow with short 3pt terminal horizontal stub (< 6pt arrowhead length):
        //    trimming continues 3pt into the preceding vertical segment, while end_head stays
        //    anchored at (23, 20) pointing (+1, 0) along the terminal 3pt stub.
        let z_elbow = [
            pt_xy(0.0, 0.0),
            pt_xy(20.0, 0.0),
            pt_xy(20.0, 20.0),
            pt_xy(23.0, 20.0),
        ];
        let trimmed_z = trim_connector_polyline(
            &z_elbow,
            1.0,
            ArrowHead::None,
            ArrowHead::Triangle,
            EmitTarget::Raster,
        )
        .unwrap();
        assert_eq!(trimmed_z.shaft_points.len(), 3);
        assert!(approx(trimmed_z.shaft_points[0], (0.0, 0.0)));
        assert!(approx(trimmed_z.shaft_points[1], (20.0, 0.0)));
        assert!(approx(trimmed_z.shaft_points[2], (20.0, 17.0)));
        assert_eq!(trimmed_z.start_head, None);
        let end_tri = trimmed_z.end_head.expect("expected end arrowhead");
        assert!(approx(end_tri[0], (23.0, 20.0)));
        assert!(approx(end_tri[1], (17.0, 22.8)));
        assert!(approx(end_tri[2], (17.0, 17.2)));

        // 3. Multi-segment trim on BOTH ends simultaneously (both 2pt stubs consumed + 4pt into neighbors).
        let both_stubs = trim_connector_polyline_f64(
            &[
                (0.0, 0.0),
                (2.0, 0.0),
                (2.0, 20.0),
                (22.0, 20.0),
                (22.0, 22.0),
            ],
            1.0,
            ArrowHead::Triangle,
            ArrowHead::Triangle,
            EmitTarget::Raster,
        )
        .unwrap();
        assert_eq!(both_stubs.shaft_points.len(), 3);
        assert!(approx(both_stubs.shaft_points[0], (2.0, 4.0)));
        assert!(approx(both_stubs.shaft_points[1], (2.0, 20.0)));
        assert!(approx(both_stubs.shaft_points[2], (18.0, 20.0)));
        let st = both_stubs.start_head.expect("expected start arrowhead");
        assert!(approx(st[0], (0.0, 0.0)));
        assert!(approx(st[1], (6.0, -2.8)));
        assert!(approx(st[2], (6.0, 2.8)));
        let en = both_stubs.end_head.expect("expected end arrowhead");
        assert!(approx(en[0], (22.0, 22.0)));
        assert!(approx(en[1], (19.2, 16.0)));
        assert!(approx(en[2], (24.8, 16.0)));

        // 4. `total_len <= start_trim + end_trim`: empty shaft with intact arrowheads.
        let collapsed = trim_connector_polyline_f64(
            &[(0.0, 0.0), (3.0, 0.0), (3.0, 2.0)],
            1.0,
            ArrowHead::Triangle,
            ArrowHead::Triangle,
            EmitTarget::Pdf,
        )
        .unwrap();
        assert!(collapsed.shaft_points.is_empty());
        assert!(approx(collapsed.start_head.unwrap()[0], (0.0, 0.0)));
        assert!(approx(collapsed.end_head.unwrap()[0], (3.0, 2.0)));

        // 5. Duplicate terminal and interior vertices still resolve exact terminal directions.
        let dups = trim_connector_polyline_f64(
            &[
                (0.0, 0.0),
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 0.0),
                (10.0, 10.0),
                (10.0, 10.0),
            ],
            1.0,
            ArrowHead::Triangle,
            ArrowHead::Triangle,
            EmitTarget::Raster,
        )
        .unwrap();
        assert_eq!(dups.shaft_points.len(), 3);
        assert!(approx(dups.shaft_points[0], (6.0, 0.0)));
        assert!(approx(dups.shaft_points[1], (10.0, 0.0)));
        assert!(approx(dups.shaft_points[2], (10.0, 4.0)));
        assert!(approx(dups.start_head.unwrap()[0], (0.0, 0.0)));
        assert!(approx(dups.end_head.unwrap()[0], (10.0, 10.0)));

        // 6. Degenerate `< 2` points or all-zero segments emit empty shaft and `None` arrowheads.
        for degen in [&[(1.0, 2.0)][..], &[(1.0, 2.0), (1.0, 2.0)][..]] {
            let res = trim_connector_polyline_f64(
                degen,
                1.0,
                ArrowHead::Triangle,
                ArrowHead::Triangle,
                EmitTarget::Raster,
            )
            .unwrap();
            assert!(res.shaft_points.is_empty());
            assert_eq!(res.start_head, None);
            assert_eq!(res.end_head, None);
        }

        // 7. Exact untrimmed `t = 0` / `t = 1` vertex preservation (zero 1-ULP drift).
        let exact_pts = [
            (10.123_456_7_f64, 20.765_432_1_f64),
            (33.333_333_3_f64, 20.765_432_1_f64),
            (33.333_333_3_f64, 77.777_777_7_f64),
        ];
        let untrimmed = trim_connector_polyline_f64(
            &exact_pts,
            1.0,
            ArrowHead::None,
            ArrowHead::None,
            EmitTarget::Pdf,
        )
        .unwrap();
        assert_eq!(
            untrimmed.shaft_points,
            exact_pts
                .iter()
                .map(|&(x, y)| (x as f32, y as f32))
                .collect::<Vec<_>>()
        );

        // 8. Non-finite inputs, dimension overflow, and f32 shaft coordinate overflow return Err.
        let nan_err = trim_connector_polyline_f64(
            &[(f64::NAN, 0.0), (10.0, 0.0)],
            1.0,
            ArrowHead::None,
            ArrowHead::None,
            EmitTarget::Pdf,
        )
        .unwrap_err();
        assert_eq!(nan_err.code(), ErrorCode::PdfEmitFailed);

        let f32_overflow = trim_connector_polyline_f64(
            &[(0.0, 0.0), (1.0e39, 0.0)],
            1.0,
            ArrowHead::None,
            ArrowHead::None,
            EmitTarget::Raster,
        )
        .unwrap_err();
        assert_eq!(f32_overflow.code(), ErrorCode::RasterEmitFailed);

        let seg_overflow = trim_connector_polyline_f64(
            &[(-1.0e308, 0.0), (1.0e308, 0.0)],
            1.0,
            ArrowHead::None,
            ArrowHead::None,
            EmitTarget::Pdf,
        )
        .unwrap_err();
        assert_eq!(seg_overflow.code(), ErrorCode::PdfEmitFailed);
    }
}
