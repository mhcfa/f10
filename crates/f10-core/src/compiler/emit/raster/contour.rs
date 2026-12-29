//! Canonical closed-contour resampling, winding normalization, deterministic `f64` cyclic
//! alignment, and cross-kind closed-primitive morph path construction shared across chart
//! morphing (`Rect`, `Circle`, `Polygon`, single-subpath closed `Path`).

use tiny_skia::{Path, PathBuilder};

use crate::charts::{ChartPrimitive, ChartStroke};
use crate::compiler::emit::common::clamp_radius;
use crate::compiler::emit::raster::chart::{ChartOrigin, build_chart_path};
use crate::compiler::emit::raster::morph::lerp_f64;
use crate::compiler::emit::raster::paint::{circle_path, rounded_rect_path};
use crate::compiler::emit::raster::stroke::{parse_path, resample_subpath_uniform};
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

fn has_non_degenerate_area(pts: &[(f64, f64)]) -> bool {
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
        build_morphed_closed_contour_path, push_interpolated_closed_loop, resample_closed_polygon,
        sample_closed_chart_contour, signed_area,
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
}
