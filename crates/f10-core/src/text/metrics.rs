//! Shared OpenType metric helpers (`cap_height_pt`, `cap_height_pt_at`) and checked `Pt` conversions.

use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::Metrics;
use skrifa::{FontRef, MetadataProvider as _, Tag};

use crate::fonts::{FontSet, FontVariationCoord};
use crate::geometry::Pt;
use crate::id::FontBlobId;

/// Deterministic fallback cap-height ratio when `OS/2` `sCapHeight` is absent or non-positive.
pub(crate) const CAP_HEIGHT_FALLBACK_RATIO: f32 = 0.70;

/// Shared cap-height metric helper (`OS/2` `sCapHeight` with `CAP_HEIGHT_FALLBACK_RATIO` fallback)
/// evaluated at the face's default variation location.
///
/// Returns `Pt::ZERO` when `!size.is_positive()`, and falls back deterministically to
/// `size * CAP_HEIGHT_FALLBACK_RATIO` whenever the blob/face cannot be resolved, `unitsPerEm == 0`,
/// or `OS/2` `sCapHeight` is unavailable or non-positive.
#[cfg(test)]
pub(crate) fn cap_height_pt(fonts: &FontSet, blob_id: FontBlobId, face_index: u32, size: Pt) -> Pt {
    cap_height_pt_at(fonts, blob_id, face_index, size, &[])
}

/// Evaluates `OS/2` `sCapHeight` (including `MVAR` `cpht` deltas) at `variations` via `skrifa 0.49`
/// to match `parley::FontMetrics.cap_height` bit-for-bit.
pub(crate) fn cap_height_pt_at(
    fonts: &FontSet,
    blob_id: FontBlobId,
    face_index: u32,
    size: Pt,
    variations: &[FontVariationCoord],
) -> Pt {
    if !size.is_positive() {
        return Pt::ZERO;
    }
    let Some(bytes) = fonts.blob_bytes(blob_id) else {
        return fallback_cap_height_pt(size);
    };
    cap_height_from_bytes(bytes, face_index, size, variations)
}

pub(crate) fn cap_height_from_bytes(
    bytes: &[u8],
    face_index: u32,
    size: Pt,
    variations: &[FontVariationCoord],
) -> Pt {
    if !size.is_positive() {
        return Pt::ZERO;
    }
    let fallback = fallback_cap_height_pt(size);
    let Ok(font_ref) = FontRef::from_index(bytes, face_index) else {
        return fallback;
    };

    let metrics = if variations.is_empty() {
        Metrics::new(&font_ref, Size::new(size.get()), LocationRef::default())
    } else {
        let location = font_ref.axes().location(
            variations
                .iter()
                .map(|coord| (Tag::new(&coord.tag), coord.value())),
        );
        Metrics::new(&font_ref, Size::new(size.get()), &location)
    };

    // Guard `units_per_em == 0` because `skrifa::Size::linear_scale(0)` returns `1.0`.
    if metrics.units_per_em == 0 {
        return fallback;
    }

    let Some(cap_height) = metrics.cap_height else {
        return fallback;
    };
    if !cap_height.is_finite() || cap_height <= 0.0 {
        return fallback;
    }

    Pt::new("cap_height", cap_height).unwrap_or(fallback)
}

pub(crate) fn fallback_cap_height_pt(size: Pt) -> Pt {
    if !size.is_positive() {
        return Pt::ZERO;
    }
    size.checked_mul(CAP_HEIGHT_FALLBACK_RATIO)
        .unwrap_or(Pt::ZERO)
}

pub(crate) fn pt_from_f32_or_zero(field: &'static str, value: f32) -> Pt {
    Pt::new(field, value).unwrap_or(Pt::ZERO)
}

pub(crate) fn pt_non_negative_or_zero(field: &'static str, value: f32) -> Pt {
    Pt::non_negative(field, value).unwrap_or(Pt::ZERO)
}
