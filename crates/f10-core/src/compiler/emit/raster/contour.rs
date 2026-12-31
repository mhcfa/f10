//! Canonical closed-contour resampling, winding normalization, deterministic `f64` cyclic
//! alignment, and cross-kind closed-primitive morph path construction shared across chart
//! morphing (`Rect`, `Circle`, `Polygon`, single-subpath closed `Path`).

use tiny_skia::{Path, PathBuilder};

use crate::charts::{ChartPrimitive, ChartStroke};
use crate::compiler::emit::common::{KAPPA, clamp_radius};
use crate::compiler::emit::raster::chart::{ChartOrigin, build_chart_path};
use crate::compiler::emit::raster::morph::lerp_f64;
use crate::compiler::emit::raster::paint::{circle_path, rounded_rect_path};
use crate::compiler::emit::raster::stroke::{
    CurveSeg, cubic_arc_length, parse_path, resample_subpath_uniform,
};
use crate::error::F10Error;
use crate::spec::Rgba;

/// Canonical closed-contour vertex count (divisible by 4/8/16/32 for clean box & circle alignment).
pub(super) const CONTOUR_SAMPLE_COUNT: usize = 64;

/// Uniformly resampled closed contour paired with its source fill and stroke surfaces.
#[derive(Debug, Clone)]
pub(super) struct SampledClosedContour {
    pub points: Vec<(f64, f64)>,
    pub fill: Option<Rgba>,
    pub stroke: Option<ChartStroke>,
}

/// Computes the signed polygon area in `f64` using the shoelace formula.
pub(super) fn signed_area(pts: &[(f64, f64)]) -> f64 {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else {
        return 0.0;
    };
    let mut area2 = last.0 * first.1 - first.0 * last.1;
    for pair in pts.windows(2) {
        let [a, b] = *pair else {
            continue;
        };
        area2 += a.0 * b.1 - b.0 * a.1;
    }
    0.5 * area2
}

/// Reverses `pts_b` in place if its signed area has the opposite sign of `pts_a`.
pub(super) fn align_closed_winding(pts_a: &[(f64, f64)], pts_b: &mut [(f64, f64)]) {
    let area_a = signed_area(pts_a);
    let area_b = signed_area(pts_b);
    if (area_a > 0.0 && area_b < 0.0) || (area_a < 0.0 && area_b > 0.0) {
        pts_b.reverse();
    }
}

/// Deterministic `O(N^2)` cyclic alignment minimizing total squared distance in `f64` with
/// strict-`<` tie-breaking (preferring the smallest shift on ties).
pub(super) fn best_cyclic_shift(pts_a: &[(f64, f64)], pts_b: &[(f64, f64)]) -> usize {
    let n = pts_a.len();
    if n == 0 || n != pts_b.len() {
        return 0;
    }
    let mut best_shift = 0_usize;
    let mut best_cost = f64::INFINITY;
    for shift in 0..n {
        let mut cost = 0.0_f64;
        let (tail_b, head_b) = pts_b.split_at(shift);
        for (&(ax, ay), &(bx, by)) in pts_a.iter().zip(head_b.iter().chain(tail_b.iter())) {
            let dx = ax - bx;
            let dy = ay - by;
            cost += dx * dx + dy * dy;
        }
        if cost < best_cost {
            best_cost = cost;
            best_shift = shift;
        }
    }
    best_shift
}

#[derive(Clone, Copy)]
struct PolyEdge {
    a: (f64, f64),
    b: (f64, f64),
    len: f64,
}

/// Resamples a closed polygon (`pts.len() >= 3`, all finite, positive finite perimeter) into
/// `sample_count` uniform-arc-length vertices. Keeps perimeter-only validation so zero-thickness
/// Tier 1 `stackedArea` bands remain supported.
pub(super) fn resample_closed_polygon(
    pts: &[(f64, f64)],
    sample_count: usize,
) -> Option<Vec<(f64, f64)>> {
    if pts.len() < 3
        || sample_count == 0
        || pts.iter().any(|&(x, y)| !x.is_finite() || !y.is_finite())
    {
        return None;
    }
    let (&first, &last) = (pts.first()?, pts.last()?);
    let mut edges: Vec<PolyEdge> = Vec::with_capacity(pts.len());
    let mut perimeter = 0.0_f64;

    for pair in pts.windows(2) {
        let [a, b] = *pair else {
            continue;
        };
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        if len > 0.0 {
            edges.push(PolyEdge { a, b, len });
            perimeter += len;
        }
    }
    let close_len = (first.0 - last.0).hypot(first.1 - last.1);
    if close_len > 0.0 {
        edges.push(PolyEdge {
            a: last,
            b: first,
            len: close_len,
        });
        perimeter += close_len;
    }
    if edges.is_empty() || !perimeter.is_finite() || perimeter <= 0.0 {
        return None;
    }

    let step = perimeter / (sample_count as f64);
    let mut out = Vec::with_capacity(sample_count);
    let mut edge_idx = 0_usize;
    let mut edge_start_s = 0.0_f64;

    for i in 0..sample_count {
        if i == 0 {
            out.push(first);
            continue;
        }
        let target_s = (i as f64 * step).clamp(0.0, perimeter);
        while edge_idx + 1 < edges.len() {
            let Some(edge) = edges.get(edge_idx) else {
                break;
            };
            let edge_end_s = edge_start_s + edge.len;
            if target_s <= edge_end_s {
                break;
            }
            edge_start_s = edge_end_s;
            edge_idx += 1;
        }
        if let Some(edge) = edges.get(edge_idx) {
            let t = if edge.len > 0.0 {
                ((target_s - edge_start_s) / edge.len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let px = lerp_f64(edge.a.0, edge.b.0, t);
            let py = lerp_f64(edge.a.1, edge.b.1, t);
            if !px.is_finite() || !py.is_finite() {
                return None;
            }
            out.push((px, py));
        } else {
            out.push(first);
        }
    }

    Some(out)
}

/// Pushes a linearly interpolated closed loop onto `pb`, validating equal non-empty lengths,
/// `shift < pts_b.len()`, and finiteness of every interpolated `f32` vertex before mutating `pb`.
pub(super) fn push_interpolated_closed_loop(
    pb: &mut PathBuilder,
    pts_a: &[(f64, f64)],
    pts_b: &[(f64, f64)],
    shift: usize,
    p: f64,
) -> bool {
    if pts_a.is_empty() || pts_a.len() != pts_b.len() || shift >= pts_b.len() || !p.is_finite() {
        return false;
    }
    let (tail_b, head_b) = pts_b.split_at(shift);
    for (&(ax, ay), &(bx, by)) in pts_a.iter().zip(head_b.iter().chain(tail_b.iter())) {
        let x = lerp_f64(ax, bx, p) as f32;
        let y = lerp_f64(ay, by, p) as f32;
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
    }

    let mut started = false;
    for (&(ax, ay), &(bx, by)) in pts_a.iter().zip(head_b.iter().chain(tail_b.iter())) {
        let x = lerp_f64(ax, bx, p) as f32;
        let y = lerp_f64(ay, by, p) as f32;
        if !started {
            pb.move_to(x, y);
            started = true;
        } else {
            pb.line_to(x, y);
        }
    }
    if started {
        pb.close();
    }
    started
}

fn closed_loop_perimeter(pts: &[(f64, f64)]) -> f64 {
    let (Some(&first), Some(&last)) = (pts.first(), pts.last()) else {
        return 0.0;
    };
    let mut perimeter = (first.0 - last.0).hypot(first.1 - last.1);
    for pair in pts.windows(2) {
        let [a, b] = *pair else {
            continue;
        };
        perimeter += (b.0 - a.0).hypot(b.1 - a.1);
    }
    perimeter
}

pub(super) fn has_non_degenerate_area(pts: &[(f64, f64)]) -> bool {
    if pts.len() < 3 || pts.iter().any(|&(x, y)| !x.is_finite() || !y.is_finite()) {
        return false;
    }
    let perimeter = closed_loop_perimeter(pts);
    if !perimeter.is_finite() || perimeter <= 0.0 {
        return false;
    }
    let area = signed_area(pts);
    area.is_finite() && area.abs() > 1e-12 * perimeter * perimeter
}

/// Computes the exact shoelace area centroid of a non-degenerate closed polygon in `f64`,
/// shifting relative to the first vertex for numerical stability at large page coordinates.
pub(super) fn polygon_area_centroid(pts: &[(f64, f64)]) -> Option<(f64, f64)> {
    if !has_non_degenerate_area(pts) {
        return None;
    }
    let (&origin, &last) = (pts.first()?, pts.last()?);
    let mut area2 = 0.0_f64;
    let mut cx_acc = 0.0_f64;
    let mut cy_acc = 0.0_f64;

    let mut push_edge = |a: (f64, f64), b: (f64, f64)| {
        let ax = a.0 - origin.0;
        let ay = a.1 - origin.1;
        let bx = b.0 - origin.0;
        let by = b.1 - origin.1;
        let cross = ax * by - bx * ay;
        area2 += cross;
        cx_acc += (ax + bx) * cross;
        cy_acc += (ay + by) * cross;
    };

    for pair in pts.windows(2) {
        let [a, b] = *pair else {
            continue;
        };
        push_edge(a, b);
    }
    push_edge(last, origin);

    if !area2.is_finite() || area2 == 0.0 {
        return None;
    }
    let denom = 3.0 * area2;
    let cx = origin.0 + cx_acc / denom;
    let cy = origin.1 + cy_acc / denom;
    (cx.is_finite() && cy.is_finite()).then_some((cx, cy))
}

/// Reserve-1 Hamilton apportionment of `total_samples` across strictly positive finite edge
/// `lengths` (`!lengths.is_empty()`, `total_samples >= lengths.len()`).
///
/// Guarantees every entry is `>= 1` and the exact sum equals `total_samples` even under extreme
/// edge-length ratios (e.g. `10000:1`), tie-breaking largest remainders by ascending edge index.
pub(super) fn hamilton_apportion(lengths: &[f64], total_samples: usize) -> Option<Vec<usize>> {
    let m = lengths.len();
    if m == 0 || total_samples < m {
        return None;
    }
    let mut total_len = 0.0_f64;
    for &len in lengths {
        if !len.is_finite() || len <= 0.0 {
            return None;
        }
        total_len += len;
    }
    if !total_len.is_finite() || total_len <= 0.0 {
        return None;
    }

    let extra = total_samples - m;
    let mut counts = vec![1_usize; m];
    if extra == 0 {
        return Some(counts);
    }

    let extra_f64 = extra as f64;
    let mut remainders: Vec<(usize, f64)> = Vec::with_capacity(m);
    let mut assigned = 0_usize;
    for (idx, (&len, count_slot)) in lengths.iter().zip(counts.iter_mut()).enumerate() {
        let quota = (len / total_len) * extra_f64;
        if !quota.is_finite() || quota < 0.0 {
            return None;
        }
        let add = (quota.floor() as usize).min(extra.saturating_sub(assigned));
        *count_slot += add;
        assigned += add;
        let rem = (quota - (add as f64)).max(0.0);
        remainders.push((idx, rem));
    }

    let leftover = extra.saturating_sub(assigned);
    if leftover > 0 {
        remainders.sort_by(|&(ia, ra), &(ib, rb)| rb.total_cmp(&ra).then_with(|| ia.cmp(&ib)));
        for &(idx, _) in remainders.iter().take(leftover) {
            if let Some(slot) = counts.get_mut(idx) {
                *slot += 1;
            }
        }
    }

    Some(counts)
}

/// Sampled closed contour vertices paired with per-edge outer-perimeter flags.
pub(super) type MaskedContourSamples = (Vec<(f64, f64)>, Vec<bool>);

/// CSS / Skia proportional adjacent-corner radius clamping in `f64` for `[tl, tr, br, bl]`.
pub(super) fn clamp_per_corner_radii_f64(w: f64, h: f64, radii: [f64; 4]) -> [f64; 4] {
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return [0.0; 4];
    }
    let mut r = radii.map(|val| if val.is_finite() { val.max(0.0) } else { 0.0 });
    let mut scale = 1.0_f64;
    let top_sum = r[0] + r[1];
    if top_sum > 0.0 {
        scale = scale.min(w / top_sum);
    }
    let bot_sum = r[3] + r[2];
    if bot_sum > 0.0 {
        scale = scale.min(w / bot_sum);
    }
    let left_sum = r[0] + r[3];
    if left_sum > 0.0 {
        scale = scale.min(h / left_sum);
    }
    let right_sum = r[1] + r[2];
    if right_sum > 0.0 {
        scale = scale.min(h / right_sum);
    }
    let scale = scale.clamp(0.0, 1.0);
    for val in &mut r {
        *val *= scale;
    }
    r
}

/// Samples a per-corner rounded rectangle `[x0, y0, x1, y1]` with `[tl, tr, br, bl]` CSS
/// proportionally clamped corner radii and CW `[Top, TR, Right, BR, Bottom, BL, Left, TL]` outer
/// flags into `sample_count` CW vertices and per-edge `edge_is_outer` flags (pure IEEE-754, zero
/// trig). Filters zero-length pieces before Reserve-1 Hamilton apportionment.
pub(super) fn sample_per_corner_rounded_rect_contour(
    rect: [f64; 4],
    radii: [f64; 4],
    outer_mask: [bool; 8],
    sample_count: usize,
) -> Option<MaskedContourSamples> {
    let [x0, y0, x1, y1] = rect;
    if sample_count < 3
        || !x0.is_finite()
        || !y0.is_finite()
        || !x1.is_finite()
        || !y1.is_finite()
        || x1 <= x0
        || y1 <= y0
        || radii.iter().any(|r| !r.is_finite())
    {
        return None;
    }

    let w = x1 - x0;
    let h = y1 - y0;
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return None;
    }

    let [rtl, rtr, rbr, rbl] = clamp_per_corner_radii_f64(w, h, radii);

    let min_piece_len = 1e-12 * (w + h);
    let kappa = f64::from(KAPPA);

    struct RectPiece {
        seg: CurveSeg,
        start: (f64, f64),
        is_outer: bool,
    }

    let mut pieces: Vec<RectPiece> = Vec::with_capacity(8);
    let push_line =
        |pieces: &mut Vec<RectPiece>, p0: (f64, f64), p1: (f64, f64), is_outer: bool| {
            let len = (p1.0 - p0.0).hypot(p1.1 - p0.1);
            if len.is_finite() && len > min_piece_len {
                pieces.push(RectPiece {
                    seg: CurveSeg::Line { p0, p1, len },
                    start: p0,
                    is_outer,
                });
            }
        };
    let push_cubic = |pieces: &mut Vec<RectPiece>,
                      p0: (f64, f64),
                      p1: (f64, f64),
                      p2: (f64, f64),
                      p3: (f64, f64),
                      is_outer: bool| {
        let len = cubic_arc_length(p0, p1, p2, p3);
        if len.is_finite() && len > min_piece_len {
            pieces.push(RectPiece {
                seg: CurveSeg::Cubic {
                    p0,
                    p1,
                    p2,
                    p3,
                    len,
                },
                start: p0,
                is_outer,
            });
        }
    };

    // 0: Top edge
    if x1 - rtr > x0 + rtl {
        push_line(&mut pieces, (x0 + rtl, y0), (x1 - rtr, y0), outer_mask[0]);
    }
    // 1: TR corner
    if rtr > 0.0 {
        let k = rtr * kappa;
        push_cubic(
            &mut pieces,
            (x1 - rtr, y0),
            (x1 - rtr + k, y0),
            (x1, y0 + rtr - k),
            (x1, y0 + rtr),
            outer_mask[1],
        );
    }
    // 2: Right edge
    if y1 - rbr > y0 + rtr {
        push_line(&mut pieces, (x1, y0 + rtr), (x1, y1 - rbr), outer_mask[2]);
    }
    // 3: BR corner
    if rbr > 0.0 {
        let k = rbr * kappa;
        push_cubic(
            &mut pieces,
            (x1, y1 - rbr),
            (x1, y1 - rbr + k),
            (x1 - rbr + k, y1),
            (x1 - rbr, y1),
            outer_mask[3],
        );
    }
    // 4: Bottom edge
    if x1 - rbr > x0 + rbl {
        push_line(&mut pieces, (x1 - rbr, y1), (x0 + rbl, y1), outer_mask[4]);
    }
    // 5: BL corner
    if rbl > 0.0 {
        let k = rbl * kappa;
        push_cubic(
            &mut pieces,
            (x0 + rbl, y1),
            (x0 + rbl - k, y1),
            (x0, y1 - rbl + k),
            (x0, y1 - rbl),
            outer_mask[5],
        );
    }
    // 6: Left edge
    if y1 - rbl > y0 + rtl {
        push_line(&mut pieces, (x0, y1 - rbl), (x0, y0 + rtl), outer_mask[6]);
    }
    // 7: TL corner
    if rtl > 0.0 {
        let k = rtl * kappa;
        push_cubic(
            &mut pieces,
            (x0, y0 + rtl),
            (x0, y0 + rtl - k),
            (x0 + rtl - k, y0),
            (x0 + rtl, y0),
            outer_mask[7],
        );
    }

    if pieces.is_empty() || sample_count < pieces.len() {
        return None;
    }

    let lengths: Vec<f64> = pieces.iter().map(|p| p.seg.len()).collect();
    let counts = hamilton_apportion(&lengths, sample_count)?;

    let mut points = Vec::with_capacity(sample_count);
    let mut edge_is_outer = Vec::with_capacity(sample_count);
    for (piece, n_piece) in pieces.iter().zip(counts) {
        let denom = n_piece as f64;
        for k in 0..n_piece {
            let pt = if k == 0 {
                piece.start
            } else {
                piece
                    .seg
                    .point_at_dist(((k as f64) / denom) * piece.seg.len())
            };
            if !pt.0.is_finite() || !pt.1.is_finite() {
                return None;
            }
            points.push(pt);
            edge_is_outer.push(piece.is_outer);
        }
    }

    if points.len() != sample_count
        || edge_is_outer.len() != sample_count
        || !has_non_degenerate_area(&points)
    {
        return None;
    }

    Some((points, edge_is_outer))
}

/// Builds a masked contour border path over closed vertex ring `pts` where edge `i` (`pts[i] ->
/// pts[(i + 1) % n]`) is active iff `edge_is_outer[i] == select_outer`.
///
/// Merges consecutive active edges cyclically across `(n - 1) -> 0` into continuous open subpaths,
/// or emits one closed loop when every edge is active.
pub(super) fn build_masked_contour_border_path(
    pts: &[(f64, f64)],
    edge_is_outer: &[bool],
    select_outer: bool,
) -> Option<Path> {
    let n = pts.len();
    if n < 3 || n != edge_is_outer.len() {
        return None;
    }
    for &(x, y) in pts {
        let (x32, y32) = (x as f32, y as f32);
        if !x32.is_finite() || !y32.is_finite() {
            return None;
        }
    }

    let first_inactive = edge_is_outer.iter().position(|&flag| flag != select_outer);
    let mut pb = PathBuilder::new();
    match first_inactive {
        None => {
            // Every edge is active: emit one closed loop.
            let first = pts.first()?;
            pb.move_to(first.0 as f32, first.1 as f32);
            for &(x, y) in pts.get(1..)? {
                pb.line_to(x as f32, y as f32);
            }
            pb.close();
            pb.finish()
        }
        Some(gap_idx) => {
            let mut run_started = false;
            let mut any_emitted = false;
            for step in 1..=n {
                let edge_idx = (gap_idx + step) % n;
                if edge_is_outer.get(edge_idx) != Some(&select_outer) {
                    run_started = false;
                    continue;
                }
                let start_pt = pts.get(edge_idx)?;
                let end_pt = pts.get((edge_idx + 1) % n)?;
                if !run_started {
                    pb.move_to(start_pt.0 as f32, start_pt.1 as f32);
                    run_started = true;
                }
                pb.line_to(end_pt.0 as f32, end_pt.1 as f32);
                any_emitted = true;
            }
            if any_emitted { pb.finish() } else { None }
        }
    }
}

/// Samples a closed single-loop `ChartPrimitive` (`Rect` sharp/rounded, `Circle`, `Polygon`,
/// single-subpath closed `Path`) into `sample_count` uniform-arc-length vertices using pure
/// IEEE-754 geometry (zero `sin`/`cos`) for native-vs-WASM SIMD128 bit parity.
///
/// Returns `Ok(None)` for `Line`, open `Path`, multi-subpath hollow `Path` (e.g. 1-slice donut),
/// non-leaf primitives, or zero-size/zero-area/non-finite degenerate shapes.
pub(super) fn sample_closed_chart_contour(
    prim: &ChartPrimitive,
    origin: ChartOrigin,
    sample_count: usize,
) -> Result<Option<SampledClosedContour>, F10Error> {
    if sample_count < 3 || !origin.ox.is_finite() || !origin.oy.is_finite() {
        return Ok(None);
    }

    match prim {
        ChartPrimitive::Rect {
            rect,
            radius,
            fill,
            stroke,
        } => {
            let x_f64 = origin.ox + f64::from(rect.x().get());
            let y_f64 = origin.oy + f64::from(rect.y().get());
            let w_f64 = f64::from(rect.width().get());
            let h_f64 = f64::from(rect.height().get());
            let r_raw = radius.get();
            if !x_f64.is_finite()
                || !y_f64.is_finite()
                || !w_f64.is_finite()
                || !h_f64.is_finite()
                || !r_raw.is_finite()
                || w_f64 <= 0.0
                || h_f64 <= 0.0
                || !(x_f64 + w_f64).is_finite()
                || !(y_f64 + h_f64).is_finite()
            {
                return Ok(None);
            }

            let clamped_r = clamp_radius(r_raw, rect.width().get(), rect.height().get());
            let pts = if clamped_r > 0.0 {
                let (x32, y32, w32, h32) = (x_f64 as f32, y_f64 as f32, w_f64 as f32, h_f64 as f32);
                let Some(path) = rounded_rect_path(x32, y32, w32, h32, clamped_r) else {
                    return Ok(None);
                };
                let parsed = parse_path(&path);
                let [sp] = parsed.subpaths.as_slice() else {
                    return Ok(None);
                };
                if !sp.closed {
                    return Ok(None);
                }
                resample_subpath_uniform(sp, sample_count)
            } else {
                let corners = [
                    (x_f64, y_f64),
                    (x_f64 + w_f64, y_f64),
                    (x_f64 + w_f64, y_f64 + h_f64),
                    (x_f64, y_f64 + h_f64),
                ];
                let Some(resampled) = resample_closed_polygon(&corners, sample_count) else {
                    return Ok(None);
                };
                resampled
            };

            if pts.len() != sample_count || !has_non_degenerate_area(&pts) {
                return Ok(None);
            }
            Ok(Some(SampledClosedContour {
                points: pts,
                fill: *fill,
                stroke: *stroke,
            }))
        }
        ChartPrimitive::Circle {
            center,
            radius,
            fill,
            stroke,
        } => {
            let cx_f64 = origin.ox + f64::from(center.x.get());
            let cy_f64 = origin.oy + f64::from(center.y.get());
            let r = radius.get();
            let (cx32, cy32) = (cx_f64 as f32, cy_f64 as f32);
            if !cx32.is_finite() || !cy32.is_finite() || !r.is_finite() || r <= 0.0 {
                return Ok(None);
            }
            let Some(path) = circle_path(cx32, cy32, r) else {
                return Ok(None);
            };
            let parsed = parse_path(&path);
            let [sp] = parsed.subpaths.as_slice() else {
                return Ok(None);
            };
            if !sp.closed {
                return Ok(None);
            }
            let pts = resample_subpath_uniform(sp, sample_count);
            if pts.len() != sample_count || !has_non_degenerate_area(&pts) {
                return Ok(None);
            }
            Ok(Some(SampledClosedContour {
                points: pts,
                fill: *fill,
                stroke: *stroke,
            }))
        }
        ChartPrimitive::Polygon {
            points,
            fill,
            stroke,
        } => {
            if points.len() < 3 {
                return Ok(None);
            }
            let raw_pts: Vec<(f64, f64)> = points
                .iter()
                .map(|pt| {
                    (
                        origin.ox + f64::from(pt.x.get()),
                        origin.oy + f64::from(pt.y.get()),
                    )
                })
                .collect();
            if !has_non_degenerate_area(&raw_pts) {
                return Ok(None);
            }
            let Some(pts) = resample_closed_polygon(&raw_pts, sample_count) else {
                return Ok(None);
            };
            if pts.len() != sample_count || !has_non_degenerate_area(&pts) {
                return Ok(None);
            }
            Ok(Some(SampledClosedContour {
                points: pts,
                fill: *fill,
                stroke: *stroke,
            }))
        }
        ChartPrimitive::Path {
            commands,
            fill,
            stroke,
        } => {
            let Some(path) = build_chart_path(origin, commands)? else {
                return Ok(None);
            };
            let parsed = parse_path(&path);
            let [sp] = parsed.subpaths.as_slice() else {
                return Ok(None);
            };
            if !sp.closed {
                return Ok(None);
            }
            let pts = resample_subpath_uniform(sp, sample_count);
            if pts.len() != sample_count || !has_non_degenerate_area(&pts) {
                return Ok(None);
            }
            Ok(Some(SampledClosedContour {
                points: pts,
                fill: *fill,
                stroke: *stroke,
            }))
        }
        ChartPrimitive::Line { .. }
        | ChartPrimitive::ClipRect { .. }
        | ChartPrimitive::Text(_)
        | ChartPrimitive::Tagged { .. } => Ok(None),
    }
}

/// Aligns winding and cyclic starting offset between two equal-length closed contours and builds
/// the interpolated closed `tiny_skia::Path` at `p`.
pub(super) fn build_morphed_closed_contour_path(
    pts_a: &[(f64, f64)],
    pts_b: &mut [(f64, f64)],
    p: f64,
) -> Option<Path> {
    if pts_a.len() < 3
        || pts_a.len() != pts_b.len()
        || !p.is_finite()
        || pts_a.iter().any(|&(x, y)| !x.is_finite() || !y.is_finite())
        || pts_b.iter().any(|&(x, y)| !x.is_finite() || !y.is_finite())
    {
        return None;
    }
    align_closed_winding(pts_a, pts_b);
    let shift = best_cyclic_shift(pts_a, pts_b);
    let mut pb = PathBuilder::new();
    if !push_interpolated_closed_loop(&mut pb, pts_a, pts_b, shift, p) {
        return None;
    }
    pb.finish()
}

#[cfg(test)]
mod tests {
    use super::{
        CONTOUR_SAMPLE_COUNT, align_closed_winding, best_cyclic_shift,
        build_masked_contour_border_path, build_morphed_closed_contour_path,
        clamp_per_corner_radii_f64, hamilton_apportion, polygon_area_centroid,
        push_interpolated_closed_loop, resample_closed_polygon, sample_closed_chart_contour,
        sample_per_corner_rounded_rect_contour, signed_area,
    };
    use crate::charts::{ChartPrimitive, ChartStroke, PathCommand};
    use crate::compiler::emit::raster::chart::ChartOrigin;
    use crate::geometry::{Point, Pt, Rect};
    use crate::id::NodeId;
    use crate::spec::{Rgba, StrokeStyle};
    use tiny_skia::PathBuilder;

    fn test_origin() -> ChartOrigin {
        ChartOrigin {
            node_id: NodeId::new(0),
            ox: 10.0,
            oy: 20.0,
        }
    }

    fn pt_val(v: f32) -> Pt {
        Pt::new("test_pt", v).unwrap()
    }

    fn point(x: f32, y: f32) -> Point {
        Point {
            x: pt_val(x),
            y: pt_val(y),
        }
    }

    #[test]
    fn scenario1_samples_sharp_and_rounded_rects_circle_polygon_and_closed_path() {
        let origin = test_origin();
        let fill = Some(Rgba {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        });
        let stroke = Some(ChartStroke {
            color: Rgba {
                r: 0,
                g: 0,
                b: 255,
                a: 255,
            },
            width: Pt::positive("w", 2.0).unwrap(),
            style: StrokeStyle::Solid,
        });

        // 1. Sharp Rect
        let sharp_rect = ChartPrimitive::Rect {
            rect: Rect::new(pt_val(0.0), pt_val(0.0), pt_val(80.0), pt_val(40.0)).unwrap(),
            radius: Pt::ZERO,
            fill,
            stroke,
        };
        let c_sharp = sample_closed_chart_contour(&sharp_rect, origin, CONTOUR_SAMPLE_COUNT)
            .unwrap()
            .expect("sharp rect must sample");
        assert_eq!(c_sharp.points.len(), CONTOUR_SAMPLE_COUNT);
        assert_eq!(c_sharp.fill, fill);
        assert_eq!(c_sharp.stroke, stroke);
        assert!(
            c_sharp
                .points
                .iter()
                .all(|&(x, y)| x.is_finite() && y.is_finite())
        );
        // Area of 80x40 sharp rect is 3200.
        assert!(
            (signed_area(&c_sharp.points).abs() - 3200.0).abs() < 25.0,
            "sharp rect sampled area expected ~3200, got {}",
            signed_area(&c_sharp.points).abs()
        );
        // Verify uniform chord lengths around sharp perimeter (perimeter = 240, step = 3.75).
        for pair in c_sharp.points.windows(2) {
            let d = (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
            assert!(
                d > 2.5 && d <= 3.75 + 1e-6,
                "sharp rect chord {d} out of expected range"
            );
        }

        // 2. Rounded Rect (radius > 0): corner samples must stay cleanly inside outer sharp corner!
        let rounded_rect = ChartPrimitive::Rect {
            rect: Rect::new(pt_val(0.0), pt_val(0.0), pt_val(80.0), pt_val(40.0)).unwrap(),
            radius: pt_val(12.0),
            fill,
            stroke: None,
        };
        let c_round = sample_closed_chart_contour(&rounded_rect, origin, CONTOUR_SAMPLE_COUNT)
            .unwrap()
            .expect("rounded rect must sample");
        assert_eq!(c_round.points.len(), CONTOUR_SAMPLE_COUNT);
        // Top-left sharp corner is (10, 20). Corner arc center is (22, 32) with radius 12;
        // every sample in the top-left corner quadrant must have distance >= 11.8 from (22, 32)
        // and no sample can sit within 3pt of the outer sharp corner (10, 20)!
        let min_dist_to_outer_corner = c_round
            .points
            .iter()
            .map(|&(x, y)| (x - 10.0).hypot(y - 20.0))
            .fold(f64::INFINITY, f64::min);
        assert!(
            min_dist_to_outer_corner > 4.0,
            "rounded rect samples must curve cleanly inside sharp corner (min dist = {min_dist_to_outer_corner})"
        );
        // Rounded area = 80*40 - (4 - pi)*12^2 ≈ 3200 - 123.6 = 3076.4
        assert!(
            (signed_area(&c_round.points).abs() - 3076.4).abs() < 30.0,
            "rounded rect area expected ~3076.4, got {}",
            signed_area(&c_round.points).abs()
        );

        // 3. Stadium/circle-clamped rounded Rect (`radius >= min(w, h) / 2`)
        let stadium_rect = ChartPrimitive::Rect {
            rect: Rect::new(pt_val(0.0), pt_val(0.0), pt_val(40.0), pt_val(40.0)).unwrap(),
            radius: pt_val(30.0), // clamped to 20.0 -> full circle!
            fill,
            stroke: None,
        };
        let c_stadium = sample_closed_chart_contour(&stadium_rect, origin, CONTOUR_SAMPLE_COUNT)
            .unwrap()
            .expect("stadium/circle clamped rect must sample");
        assert_eq!(c_stadium.points.len(), CONTOUR_SAMPLE_COUNT);
        let expected_circle_area = std::f64::consts::PI * 20.0 * 20.0;
        assert!(
            (signed_area(&c_stadium.points).abs() - expected_circle_area).abs() < 20.0,
            "clamped circle-rect area expected ~{expected_circle_area}, got {}",
            signed_area(&c_stadium.points).abs()
        );

        // 4. Circle (pure IEEE-754 circle_path sampling)
        let circle = ChartPrimitive::Circle {
            center: point(40.0, 20.0),
            radius: pt_val(20.0),
            fill,
            stroke: None,
        };
        let c_circle = sample_closed_chart_contour(&circle, origin, CONTOUR_SAMPLE_COUNT)
            .unwrap()
            .expect("circle must sample");
        assert_eq!(c_circle.points.len(), CONTOUR_SAMPLE_COUNT);
        // Center in page coords is (50, 40), radius 20.
        for &(x, y) in &c_circle.points {
            let r = (x - 50.0).hypot(y - 40.0);
            assert!(
                (r - 20.0).abs() < 0.05,
                "circle sample ({x},{y}) radius {r} deviates from 20.0"
            );
        }

        // 5. Polygon including duplicate closing vertex
        let poly_dup = ChartPrimitive::Polygon {
            points: vec![
                point(0.0, 0.0),
                point(40.0, 0.0),
                point(40.0, 40.0),
                point(0.0, 40.0),
                point(0.0, 0.0),
            ],
            fill,
            stroke: None,
        };
        let c_poly = sample_closed_chart_contour(&poly_dup, origin, CONTOUR_SAMPLE_COUNT)
            .unwrap()
            .expect("polygon with duplicate closing vertex must sample");
        assert_eq!(c_poly.points.len(), CONTOUR_SAMPLE_COUNT);
        assert!(
            (signed_area(&c_poly.points).abs() - 1600.0).abs() < 15.0,
            "polygon area expected ~1600, got {}",
            signed_area(&c_poly.points).abs()
        );

        // 6. Single-subpath closed Path (wedge with cubic arc)
        let closed_path = ChartPrimitive::Path {
            commands: vec![
                PathCommand::MoveTo(point(40.0, 20.0)),
                PathCommand::LineTo(point(60.0, 20.0)),
                PathCommand::CubicTo {
                    ctrl1: point(60.0, 31.0),
                    ctrl2: point(51.0, 40.0),
                    to: point(40.0, 40.0),
                },
                PathCommand::Close,
            ],
            fill,
            stroke: None,
        };
        let c_path = sample_closed_chart_contour(&closed_path, origin, CONTOUR_SAMPLE_COUNT)
            .unwrap()
            .expect("single-subpath closed path must sample");
        assert_eq!(c_path.points.len(), CONTOUR_SAMPLE_COUNT);
        assert!(signed_area(&c_path.points).abs() > 250.0);

        // 7. Opposite winding alignment preserves area (non-collapse) and builds valid Path
        let mut rev_circle = c_circle.points.clone();
        rev_circle.reverse();
        assert!(signed_area(&c_sharp.points) * signed_area(&rev_circle) < 0.0);
        let morphed_path = build_morphed_closed_contour_path(&c_sharp.points, &mut rev_circle, 0.5)
            .expect("morphed contour path must build");
        assert!(signed_area(&c_sharp.points) * signed_area(&rev_circle) > 0.0);
        let mb = morphed_path.bounds();
        assert!(mb.width() > 30.0 && mb.height() > 30.0);
    }

    #[test]
    fn scenario1_rejects_multi_subpath_open_line_collinear_and_degenerate_inputs() {
        let origin = test_origin();
        let fill = Some(Rgba {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        });
        let stroke = ChartStroke {
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            width: Pt::positive("w", 1.0).unwrap(),
            style: StrokeStyle::Solid,
        };

        // 1. 2-subpath hollow ring Path (1-slice donut) -> must return Ok(None)!
        let hollow_ring = ChartPrimitive::Path {
            commands: vec![
                // Outer CW square
                PathCommand::MoveTo(point(0.0, 0.0)),
                PathCommand::LineTo(point(40.0, 0.0)),
                PathCommand::LineTo(point(40.0, 40.0)),
                PathCommand::LineTo(point(0.0, 40.0)),
                PathCommand::Close,
                // Inner CCW square hole
                PathCommand::MoveTo(point(10.0, 10.0)),
                PathCommand::LineTo(point(10.0, 30.0)),
                PathCommand::LineTo(point(30.0, 30.0)),
                PathCommand::LineTo(point(30.0, 10.0)),
                PathCommand::Close,
            ],
            fill,
            stroke: None,
        };
        assert!(
            sample_closed_chart_contour(&hollow_ring, origin, CONTOUR_SAMPLE_COUNT)
                .unwrap()
                .is_none(),
            "2-subpath hollow ring must return Ok(None)"
        );

        // 2. Open Path -> Ok(None)
        let open_path = ChartPrimitive::Path {
            commands: vec![
                PathCommand::MoveTo(point(0.0, 0.0)),
                PathCommand::LineTo(point(40.0, 0.0)),
                PathCommand::LineTo(point(40.0, 40.0)),
            ],
            fill: None,
            stroke: Some(stroke),
        };
        assert!(
            sample_closed_chart_contour(&open_path, origin, CONTOUR_SAMPLE_COUNT)
                .unwrap()
                .is_none(),
            "open Path must return Ok(None)"
        );

        // 3. Line -> Ok(None)
        let line = ChartPrimitive::Line {
            start: point(0.0, 0.0),
            end: point(40.0, 40.0),
            stroke,
        };
        assert!(
            sample_closed_chart_contour(&line, origin, CONTOUR_SAMPLE_COUNT)
                .unwrap()
                .is_none(),
            "Line must return Ok(None)"
        );

        // 4. Collinear zero-area Polygon -> Ok(None) for sample_closed_chart_contour,
        //    while resample_closed_polygon still works for Tier 1 zero-thickness stackedArea!
        let collinear_poly = ChartPrimitive::Polygon {
            points: vec![point(0.0, 0.0), point(50.0, 0.0), point(100.0, 0.0)],
            fill,
            stroke: None,
        };
        assert!(
            sample_closed_chart_contour(&collinear_poly, origin, CONTOUR_SAMPLE_COUNT)
                .unwrap()
                .is_none(),
            "collinear zero-area Polygon must return Ok(None)"
        );
        let collinear_f64 = vec![(0.0, 0.0), (50.0, 0.0), (100.0, 0.0)];
        assert!(
            resample_closed_polygon(&collinear_f64, CONTOUR_SAMPLE_COUNT).is_some(),
            "resample_closed_polygon must stay perimeter-only for Tier 1 zero-thickness bands"
        );

        // 5. Zero-size Rect and zero-radius Circle -> Ok(None)
        let zero_rect = ChartPrimitive::Rect {
            rect: Rect::new(pt_val(0.0), pt_val(0.0), Pt::ZERO, pt_val(40.0)).unwrap(),
            radius: Pt::ZERO,
            fill,
            stroke: None,
        };
        assert!(
            sample_closed_chart_contour(&zero_rect, origin, CONTOUR_SAMPLE_COUNT)
                .unwrap()
                .is_none()
        );
        let zero_circle = ChartPrimitive::Circle {
            center: point(10.0, 10.0),
            radius: Pt::ZERO,
            fill,
            stroke: None,
        };
        assert!(
            sample_closed_chart_contour(&zero_circle, origin, CONTOUR_SAMPLE_COUNT)
                .unwrap()
                .is_none()
        );

        // 6. Non-finite inputs rejected cleanly by resample_closed_polygon,
        //    push_interpolated_closed_loop, sample_closed_chart_contour, and
        //    build_morphed_closed_contour_path.
        assert!(
            resample_closed_polygon(&[(0.0, 0.0), (f64::NAN, 0.0), (10.0, 10.0)], 16).is_none()
        );
        let mut pb = PathBuilder::new();
        assert!(!push_interpolated_closed_loop(
            &mut pb,
            &[(0.0, 0.0), (10.0, 0.0)],
            &[(0.0, 0.0), (10.0, 0.0)],
            2, // shift >= len
            0.5
        ));
        assert!(!push_interpolated_closed_loop(
            &mut pb,
            &[(0.0, 0.0), (10.0, 0.0)],
            &[(0.0, 0.0)], // mismatched len
            0,
            0.5
        ));
        assert!(!push_interpolated_closed_loop(
            &mut pb,
            &[(0.0, 0.0), (f64::INFINITY, 0.0)],
            &[(0.0, 0.0), (10.0, 0.0)],
            0,
            0.5
        ));
        assert!(
            sample_closed_chart_contour(
                &ChartPrimitive::Rect {
                    rect: Rect::new(pt_val(0.0), pt_val(0.0), pt_val(10.0), pt_val(10.0)).unwrap(),
                    radius: Pt::ZERO,
                    fill,
                    stroke: None,
                },
                ChartOrigin {
                    node_id: NodeId::new(0),
                    ox: f64::NAN,
                    oy: 0.0,
                },
                CONTOUR_SAMPLE_COUNT
            )
            .unwrap()
            .is_none()
        );

        // 7. Symmetric tie-breaking in best_cyclic_shift deterministically picks smallest shift.
        let sq = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        // Shifted by 1 -> cost of shift=3 is 0 (exact match!), while rotated 180 degrees with
        // concentric smaller square gives exact tie on symmetric reflections.
        let mut same = sq.clone();
        align_closed_winding(&sq, &mut same);
        assert_eq!(best_cyclic_shift(&sq, &same), 0);
        // Circle-like symmetric points centered at origin against a single collapsed point at origin:
        // every shift has identical squared distance -> strict-`<` tie-break picks shift 0!
        let sym_a = vec![(10.0, 0.0), (0.0, 10.0), (-10.0, 0.0), (0.0, -10.0)];
        let sym_b = vec![(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)];
        assert_eq!(best_cyclic_shift(&sym_a, &sym_b), 0);
    }

    #[test]
    fn polygon_area_centroid_computes_exact_centroids_and_rejects_degenerate() {
        // Asymmetric L-shape: 40x20 bottom bar [0..40, 20..40] (area 800, centroid (20, 30))
        // + 20x20 top-left square [0..20, 0..20] (area 400, centroid (10, 10))
        // Total area 1200 -> centroid = ((800*20 + 400*10)/1200, (800*30 + 400*10)/1200)
        // = (50/3, 70/3).
        let l_shape = vec![
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 20.0),
            (40.0, 20.0),
            (40.0, 40.0),
            (0.0, 40.0),
        ];
        let (cx, cy) = polygon_area_centroid(&l_shape).expect("L-shape centroid");
        assert!((cx - 50.0 / 3.0).abs() < 1e-9);
        assert!((cy - 70.0 / 3.0).abs() < 1e-9);

        // Large-coordinate shifted non-convex Plus centered at (5000.0, 3000.0).
        let (ox, oy, e, t) = (5000.0, 3000.0, 6.0, 2.0);
        let plus = vec![
            (ox - t, oy - e),
            (ox + t, oy - e),
            (ox + t, oy - t),
            (ox + e, oy - t),
            (ox + e, oy + t),
            (ox + t, oy + t),
            (ox + t, oy + e),
            (ox - t, oy + e),
            (ox - t, oy + t),
            (ox - e, oy + t),
            (ox - e, oy - t),
            (ox - t, oy - t),
        ];
        let (px, py) = polygon_area_centroid(&plus).expect("Plus centroid");
        assert!((px - ox).abs() < 1e-9 && (py - oy).abs() < 1e-9);

        // Reject degenerate/collinear/NaN polygons.
        assert!(polygon_area_centroid(&[(0.0, 0.0), (10.0, 0.0)]).is_none());
        assert!(polygon_area_centroid(&[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)]).is_none());
        assert!(polygon_area_centroid(&[(0.0, 0.0), (f64::NAN, 0.0), (10.0, 10.0)]).is_none());
    }

    #[test]
    fn hamilton_apportion_preserves_exact_sum_and_min_one_on_extreme_ratios() {
        // Extreme 10000:1:1 ratio must still allocate >= 1 to tiny edges and sum to exactly 64.
        let extreme = hamilton_apportion(&[10_000.0, 1.0, 1.0], CONTOUR_SAMPLE_COUNT).unwrap();
        assert_eq!(extreme.len(), 3);
        assert!(extreme.iter().all(|&c| c >= 1));
        assert_eq!(extreme.iter().sum::<usize>(), CONTOUR_SAMPLE_COUNT);
        assert_eq!(extreme, vec![62, 1, 1]);

        // Equal lengths tie-break deterministically by ascending edge index.
        let equal3 = hamilton_apportion(&[1.0, 1.0, 1.0], CONTOUR_SAMPLE_COUNT).unwrap();
        assert_eq!(equal3, vec![22, 21, 21]);
        assert_eq!(equal3.iter().sum::<usize>(), CONTOUR_SAMPLE_COUNT);

        // Exact boundary total_samples == lengths.len() -> all 1s.
        let exact_min = hamilton_apportion(&[100.0, 1.0, 50.0, 0.01], 4).unwrap();
        assert_eq!(exact_min, vec![1, 1, 1, 1]);

        // Reject invalid inputs cleanly.
        assert!(hamilton_apportion(&[], 64).is_none());
        assert!(hamilton_apportion(&[1.0, 2.0, 3.0], 2).is_none());
        assert!(hamilton_apportion(&[1.0, 0.0, 3.0], 64).is_none());
        assert!(hamilton_apportion(&[1.0, -2.0, 3.0], 64).is_none());
        assert!(hamilton_apportion(&[1.0, f64::NAN, 3.0], 64).is_none());
        assert!(hamilton_apportion(&[1.0, f64::INFINITY, 3.0], 64).is_none());
    }

    #[test]
    fn sample_per_corner_rounded_rect_contour_preserves_outer_mask_and_clamping() {
        // 1. Top-left rounded slice (outer top+left, inner right+bottom): TL radius 10, others 0.
        let outer_mask = [true, false, false, false, false, false, true, true];
        let (pts, mask) = sample_per_corner_rounded_rect_contour(
            [10.0, 20.0, 90.0, 60.0],
            [10.0, 0.0, 0.0, 0.0],
            outer_mask,
            CONTOUR_SAMPLE_COUNT,
        )
        .expect("per-corner rounded rect must sample");
        assert_eq!(pts.len(), CONTOUR_SAMPLE_COUNT);
        assert_eq!(mask.len(), CONTOUR_SAMPLE_COUNT);
        assert!(signed_area(&pts) > 0.0, "must be CW in screen coordinates");
        // Expected area = 80*40 - (1 - pi/4)*10^2 ≈ 3200 - 21.46 = 3178.54.
        assert!((signed_area(&pts) - 3178.54).abs() < 5.0);
        // Verify outer/inner mask: top+left+TL are outer, right+bottom are inner.
        let outer_count = mask.iter().filter(|&&f| f).count();
        let inner_count = mask.iter().filter(|&&f| !f).count();
        assert!(outer_count > 10 && inner_count > 10);
        // Every outer edge must lie on y=20 (top), x=10 (left), or TL arc [10..20, 20..30].
        for (i, &is_out) in mask.iter().enumerate() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            let mx = 0.5 * (a.0 + b.0);
            let my = 0.5 * (a.1 + b.1);
            if is_out {
                assert!(
                    (my - 20.0).abs() < 1e-3
                        || (mx - 10.0).abs() < 1e-3
                        || (mx <= 20.0 + 1e-3 && my <= 30.0 + 1e-3),
                    "outer edge midpoint ({mx},{my}) not on top/left/TL"
                );
            } else {
                assert!(
                    (mx - 90.0).abs() < 1e-3 || (my - 60.0).abs() < 1e-3,
                    "inner edge midpoint ({mx},{my}) not on right/bottom"
                );
            }
        }

        // 2. CSS proportional radius clamping to full circle (40x40 with radii [50; 4] -> [20; 4]).
        let (c_pts, c_mask) = sample_per_corner_rounded_rect_contour(
            [0.0, 0.0, 40.0, 40.0],
            [50.0; 4],
            [true; 8],
            CONTOUR_SAMPLE_COUNT,
        )
        .expect("circle-clamped rounded rect must sample");
        assert_eq!(c_pts.len(), CONTOUR_SAMPLE_COUNT);
        assert!(c_mask.iter().all(|&f| f));
        for &(x, y) in &c_pts {
            assert!(((x - 20.0).hypot(y - 20.0) - 20.0).abs() < 0.05);
        }

        // 3. Large-coordinate tiny rect where `x1 - rtr` can round below `x0 + rtl` in f64:
        //    line guards must suppress backward reversal edges on collapsed straight spans.
        let tiny_x0 = 500.0;
        let tiny_y0 = 500.0;
        let tiny_x1 = tiny_x0 + 0.001;
        let tiny_y1 = tiny_y0 + 0.001;
        let (t_pts, t_mask) = sample_per_corner_rounded_rect_contour(
            [tiny_x0, tiny_y0, tiny_x1, tiny_y1],
            [4.0, 1.0, 0.0, 0.0],
            [true, false, false, false, false, false, false, false],
            CONTOUR_SAMPLE_COUNT,
        )
        .expect("tiny high-coordinate clamped rounded rect must sample cleanly");
        assert_eq!(t_pts.len(), CONTOUR_SAMPLE_COUNT);
        assert_eq!(t_mask.len(), CONTOUR_SAMPLE_COUNT);
        assert!(signed_area(&t_pts) > 0.0);
        for (i, &is_top) in t_mask.iter().enumerate() {
            let a = t_pts[i];
            let b = t_pts[(i + 1) % t_pts.len()];
            if is_top {
                assert!(
                    b.0 >= a.0,
                    "guarded top edge must never emit a backward segment: {a:?} -> {b:?}"
                );
            }
            if (a.1 - tiny_y0).abs() <= 1e-12 && (b.1 - tiny_y0).abs() <= 1e-12 {
                assert!(
                    b.0 >= a.0,
                    "top-boundary segment must advance CW (+x): {a:?} -> {b:?}"
                );
            }
        }
        assert_eq!(
            clamp_per_corner_radii_f64(0.0, 10.0, [4.0, 1.0, 0.0, 0.0]),
            [0.0; 4]
        );
        assert_eq!(
            clamp_per_corner_radii_f64(10.0, 10.0, [f64::NAN, -2.0, 4.0, 6.0]),
            [0.0, 0.0, 4.0, 6.0]
        );

        // 4. Reject degenerate / non-finite rects and radii.
        assert!(
            sample_per_corner_rounded_rect_contour(
                [10.0, 0.0, 10.0, 20.0],
                [0.0; 4],
                [true; 8],
                64
            )
            .is_none()
        );
        assert!(
            sample_per_corner_rounded_rect_contour(
                [0.0, 0.0, 20.0, 20.0],
                [f64::NAN, 0.0, 0.0, 0.0],
                [true; 8],
                64
            )
            .is_none()
        );
        assert!(
            sample_per_corner_rounded_rect_contour([0.0, 0.0, 20.0, 20.0], [0.0; 4], [true; 8], 2)
                .is_none()
        );
    }

    #[test]
    fn build_masked_contour_border_path_merges_cyclic_runs_and_partitions_edges() {
        let ring = vec![
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 20.0),
            (0.0, 20.0),
            (-10.0, 10.0),
        ];
        // Active edges 4, 0, 1 wrap cyclically across (4 -> 0) into ONE single open subpath.
        let mask = [true, true, false, false, true];
        let outer = build_masked_contour_border_path(&ring, &mask, true).unwrap();
        let inner = build_masked_contour_border_path(&ring, &mask, false).unwrap();

        let outer_moves = outer
            .segments()
            .filter(|s| matches!(s, tiny_skia::PathSegment::MoveTo(_)))
            .count();
        let outer_lines = outer
            .segments()
            .filter(|s| matches!(s, tiny_skia::PathSegment::LineTo(_)))
            .count();
        assert_eq!(outer_moves, 1, "wraparound run must merge into 1 subpath");
        assert_eq!(outer_lines, 3, "3 active edges in outer run");
        assert!(
            !outer
                .segments()
                .any(|s| matches!(s, tiny_skia::PathSegment::Close))
        );

        let inner_moves = inner
            .segments()
            .filter(|s| matches!(s, tiny_skia::PathSegment::MoveTo(_)))
            .count();
        let inner_lines = inner
            .segments()
            .filter(|s| matches!(s, tiny_skia::PathSegment::LineTo(_)))
            .count();
        assert_eq!(inner_moves, 1, "complement edges 2, 3 form 1 subpath");
        assert_eq!(inner_lines, 2);

        // All active -> 1 closed loop; none active -> None.
        let all_closed = build_masked_contour_border_path(&ring, &[true; 5], true).unwrap();
        assert!(
            all_closed
                .segments()
                .any(|s| matches!(s, tiny_skia::PathSegment::Close))
        );
        assert!(build_masked_contour_border_path(&ring, &[true; 5], false).is_none());

        // Alternating disjoint runs (edges 0 and 2 active) -> 2 subpaths.
        let two_runs =
            build_masked_contour_border_path(&ring, &[true, false, true, false, false], true)
                .unwrap();
        let two_moves = two_runs
            .segments()
            .filter(|s| matches!(s, tiny_skia::PathSegment::MoveTo(_)))
            .count();
        assert_eq!(two_moves, 2);

        // Reject invalid inputs cleanly.
        assert!(build_masked_contour_border_path(&ring[..2], &[true, true], true).is_none());
        assert!(build_masked_contour_border_path(&ring, &[true; 4], true).is_none());
        let bad_ring = vec![(0.0, 0.0), (f64::NAN, 0.0), (10.0, 10.0)];
        assert!(build_masked_contour_border_path(&bad_ring, &[true; 3], true).is_none());
    }
}
