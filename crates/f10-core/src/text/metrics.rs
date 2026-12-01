//! Shared OpenType metric helpers (`cap_height_pt`) and checked `Pt` conversions.

use crate::fonts::FontSet;
use crate::geometry::Pt;
use crate::id::FontBlobId;

/// Deterministic fallback cap-height ratio when `OS/2` `sCapHeight` is absent or non-positive.
pub const CAP_HEIGHT_FALLBACK_RATIO: f32 = 0.70;

const TTC_TAG: [u8; 4] = *b"ttcf";
const SFNT_TRUETYPE_TAG: [u8; 4] = [0x00, 0x01, 0x00, 0x00];
const SFNT_CFF_TAG: [u8; 4] = *b"OTTO";
const SFNT_APPLE_TRUE_TAG: [u8; 4] = *b"true";
const SFNT_TYPE1_TAG: [u8; 4] = *b"typ1";
const HEAD_TAG: [u8; 4] = *b"head";
const OS2_TAG: [u8; 4] = *b"OS/2";

const TTC_HEADER_LEN: usize = 12;
const SFNT_HEADER_LEN: usize = 12;
const SFNT_TABLE_RECORD_LEN: usize = 16;
const HEAD_MIN_LEN: usize = 54;
const HEAD_UPEM_OFFSET: usize = 18;
const OS2_MIN_V2_CAP_HEIGHT_END: usize = 90;
const OS2_CAP_HEIGHT_OFFSET: usize = 88;

/// Shared cap-height metric helper (`OS/2` `sCapHeight` with `CAP_HEIGHT_FALLBACK_RATIO` fallback).
///
/// Reads `head.unitsPerEm` and `OS/2` (`version >= 2`, `sCapHeight > 0`) directly from the
/// registered font blob (supporting both single-face SFNT and multi-face `.ttc` collections)
/// and scales by `sCapHeight * (size / unitsPerEm)` to match `parley::FontMetrics.cap_height`
/// bit-for-bit. Returns `Pt::ZERO` when `!size.is_positive()`, and falls back deterministically
/// to `size * CAP_HEIGHT_FALLBACK_RATIO` whenever the blob/face cannot be resolved or `OS/2`
/// `sCapHeight` is unavailable or non-positive.
pub fn cap_height_pt(fonts: &FontSet, blob_id: FontBlobId, face_index: u32, size: Pt) -> Pt {
    if !size.is_positive() {
        return Pt::ZERO;
    }
    let fallback = fallback_cap_height_pt(size);
    let Some(bytes) = fonts.blob_bytes(blob_id) else {
        return fallback;
    };
    let Some((s_cap_height, units_per_em)) = parse_os2_cap_height(bytes, face_index) else {
        return fallback;
    };

    // Match `skrifa::metrics::Metrics::new` (`v as f32 * (ppem / units_per_em as f32)`).
    let scale = size.get() / f32::from(units_per_em);
    let scaled = f32::from(s_cap_height) * scale;
    Pt::new("cap_height", scaled).unwrap_or(fallback)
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

fn parse_os2_cap_height(bytes: &[u8], face_index: u32) -> Option<(i16, u16)> {
    let sfnt_offset = resolve_sfnt_offset(bytes, face_index)?;
    let (head_table, os2_table) = find_head_and_os2_tables(bytes, sfnt_offset)?;

    if head_table.len() < HEAD_MIN_LEN {
        return None;
    }
    let units_per_em = read_be_u16(head_table, HEAD_UPEM_OFFSET)?;
    if units_per_em == 0 {
        return None;
    }

    let version = read_be_u16(os2_table, 0)?;
    if version < 2 || os2_table.len() < OS2_MIN_V2_CAP_HEIGHT_END {
        return None;
    }
    let s_cap_height = read_be_i16(os2_table, OS2_CAP_HEIGHT_OFFSET)?;
    if s_cap_height <= 0 {
        return None;
    }

    Some((s_cap_height, units_per_em))
}

fn resolve_sfnt_offset(bytes: &[u8], face_index: u32) -> Option<usize> {
    let magic = read_tag(bytes, 0)?;
    if magic == TTC_TAG {
        let num_fonts = read_be_u32(bytes, 8)?;
        if face_index >= num_fonts {
            return None;
        }
        let slot_offset = usize::try_from(face_index)
            .ok()?
            .checked_mul(4)?
            .checked_add(TTC_HEADER_LEN)?;
        let face_offset = read_be_u32(bytes, slot_offset)?;
        usize::try_from(face_offset).ok()
    } else if face_index == 0 {
        Some(0)
    } else {
        None
    }
}

fn find_head_and_os2_tables(bytes: &[u8], sfnt_offset: usize) -> Option<(&[u8], &[u8])> {
    let sfnt_version = read_tag(bytes, sfnt_offset)?;
    if !matches!(
        sfnt_version,
        SFNT_TRUETYPE_TAG | SFNT_CFF_TAG | SFNT_APPLE_TRUE_TAG | SFNT_TYPE1_TAG
    ) {
        return None;
    }

    let num_tables = usize::from(read_be_u16(bytes, sfnt_offset.checked_add(4)?)?);
    let dir_start = sfnt_offset.checked_add(SFNT_HEADER_LEN)?;
    let dir_len = num_tables.checked_mul(SFNT_TABLE_RECORD_LEN)?;
    let dir_end = dir_start.checked_add(dir_len)?;
    if dir_end > bytes.len() {
        return None;
    }

    let mut head_table: Option<&[u8]> = None;
    let mut os2_table: Option<&[u8]> = None;

    for idx in 0..num_tables {
        let rec = dir_start.checked_add(idx.checked_mul(SFNT_TABLE_RECORD_LEN)?)?;
        let tag = read_tag(bytes, rec)?;
        if tag != HEAD_TAG && tag != OS2_TAG {
            continue;
        }
        let table_offset = usize::try_from(read_be_u32(bytes, rec.checked_add(8)?)?).ok()?;
        let table_len = usize::try_from(read_be_u32(bytes, rec.checked_add(12)?)?).ok()?;
        let table_end = table_offset.checked_add(table_len)?;
        let slice = bytes.get(table_offset..table_end)?;
        if tag == HEAD_TAG {
            head_table = Some(slice);
        } else {
            os2_table = Some(slice);
        }
        if head_table.is_some() && os2_table.is_some() {
            break;
        }
    }

    Some((head_table?, os2_table?))
}

fn read_tag(bytes: &[u8], offset: usize) -> Option<[u8; 4]> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    <[u8; 4]>::try_from(slice).ok()
}

fn read_be_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    let arr = <[u8; 2]>::try_from(slice).ok()?;
    Some(u16::from_be_bytes(arr))
}

fn read_be_i16(bytes: &[u8], offset: usize) -> Option<i16> {
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    let arr = <[u8; 2]>::try_from(slice).ok()?;
    Some(i16::from_be_bytes(arr))
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let arr = <[u8; 4]>::try_from(slice).ok()?;
    Some(u32::from_be_bytes(arr))
}
