//! Shared hermetic SFNT / TTC test font fixture builders (zero `unwrap`/`expect` for integration-test clippy parity).

use f10_fonts::DEFAULT_LATIN_FONTS;
use skrifa::FontRef;
use skrifa::raw::TableProvider as _;
use skrifa::raw::tables::glyf::{Glyph, PointFlags};
use skrifa::raw::types::{GlyphId, Point as RawPoint};

pub type SfntTable = ([u8; 4], Vec<u8>);

fn to_u16(value: usize) -> u16 {
    let Ok(converted) = u16::try_from(value) else {
        panic!("value {value} exceeds u16::MAX");
    };
    converted
}

fn to_u32(value: usize) -> u32 {
    let Ok(converted) = u32::try_from(value) else {
        panic!("value {value} exceeds u32::MAX");
    };
    converted
}

fn to_usize(value: u32) -> usize {
    let Ok(converted) = usize::try_from(value) else {
        panic!("value {value} exceeds usize::MAX");
    };
    converted
}

fn read_be_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_be_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn sfnt_checksum(data: &[u8]) -> u32 {
    let (chunks, rem) = data.as_chunks::<4>();
    let mut sum = 0_u32;
    for chunk in chunks {
        sum = sum.wrapping_add(u32::from_be_bytes(*chunk));
    }
    if !rem.is_empty() {
        let mut tail = [0_u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

pub fn read_sfnt_tables(font_bytes: &[u8]) -> ([u8; 4], Vec<SfntTable>) {
    let version = [font_bytes[0], font_bytes[1], font_bytes[2], font_bytes[3]];
    let num_tables = usize::from(read_be_u16(font_bytes, 4));
    let mut tables = Vec::with_capacity(num_tables);
    for idx in 0..num_tables {
        let rec = 12 + idx * 16;
        let tag = [
            font_bytes[rec],
            font_bytes[rec + 1],
            font_bytes[rec + 2],
            font_bytes[rec + 3],
        ];
        let offset = to_usize(read_be_u32(font_bytes, rec + 8));
        let length = to_usize(read_be_u32(font_bytes, rec + 12));
        tables.push((tag, font_bytes[offset..offset + length].to_vec()));
    }
    (version, tables)
}

pub fn build_sfnt(sfnt_version: [u8; 4], mut tables: Vec<SfntTable>) -> Vec<u8> {
    tables.sort_by_key(|(tag, _)| *tag);

    let num_tables = to_u16(tables.len());
    let entry_selector = to_u16(usize::try_from(num_tables.ilog2()).unwrap_or(0));
    let search_range = (1_u16 << entry_selector) * 16;
    let range_shift = num_tables * 16 - search_range;

    let mut out = Vec::new();
    out.extend_from_slice(&sfnt_version);
    out.extend_from_slice(&num_tables.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&range_shift.to_be_bytes());

    let dir_start = out.len();
    out.resize(dir_start + tables.len() * 16, 0);

    let mut head_offset = None;
    for (idx, (tag, data)) in tables.iter_mut().enumerate() {
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
        if tag == b"head" && data.len() >= 12 {
            data[8..12].fill(0);
            head_offset = Some(out.len());
        }
        let offset = to_u32(out.len());
        let length = to_u32(data.len());
        let checksum = sfnt_checksum(data);
        out.extend_from_slice(data);

        let rec = dir_start + idx * 16;
        out[rec..rec + 4].copy_from_slice(tag);
        out[rec + 4..rec + 8].copy_from_slice(&checksum.to_be_bytes());
        out[rec + 8..rec + 12].copy_from_slice(&offset.to_be_bytes());
        out[rec + 12..rec + 16].copy_from_slice(&length.to_be_bytes());
    }

    if let Some(head_off) = head_offset {
        let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(sfnt_checksum(&out));
        out[head_off + 8..head_off + 12].copy_from_slice(&adjustment.to_be_bytes());
    }

    out
}

pub fn pack_ttc(faces: &[&[u8]]) -> Vec<u8> {
    let num_fonts = to_u32(faces.len());
    let header_len = 12 + faces.len() * 4;
    let mut out = vec![0_u8; header_len];
    out[0..4].copy_from_slice(b"ttcf");
    out[4..6].copy_from_slice(&1_u16.to_be_bytes());
    out[6..8].copy_from_slice(&0_u16.to_be_bytes());
    out[8..12].copy_from_slice(&num_fonts.to_be_bytes());

    for (index, face) in faces.iter().enumerate() {
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
        let face_offset = to_u32(out.len());
        let offset_slot = 12 + index * 4;
        out[offset_slot..offset_slot + 4].copy_from_slice(&face_offset.to_be_bytes());

        let start = out.len();
        out.extend_from_slice(face);

        let num_tables = usize::from(read_be_u16(face, 4));
        for table_idx in 0..num_tables {
            let rec_offset = start + 12 + table_idx * 16;
            let orig = read_be_u32(&out, rec_offset + 8);
            let Some(patched) = orig.checked_add(face_offset) else {
                panic!("TTC offset overflow");
            };
            out[rec_offset + 8..rec_offset + 12].copy_from_slice(&patched.to_be_bytes());
        }
    }
    out
}

pub fn build_utf16_name_table(family: &str, subfamily: &str, postscript: &str) -> Vec<u8> {
    let full = format!("{family} {subfamily}");
    let entries: [(u16, &str); 4] = [
        (1, family),
        (2, subfamily),
        (4, full.as_str()),
        (6, postscript),
    ];

    let mut string_storage = Vec::new();
    let mut records = Vec::with_capacity(entries.len());
    for (name_id, value) in entries {
        let offset = to_u16(string_storage.len());
        let encoded: Vec<u8> = value.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let length = to_u16(encoded.len());
        string_storage.extend_from_slice(&encoded);
        records.push((name_id, length, offset));
    }

    let count = to_u16(records.len());
    let storage_offset = to_u16(6 + records.len() * 12);
    let mut out = Vec::with_capacity(usize::from(storage_offset) + string_storage.len());
    out.extend_from_slice(&0_u16.to_be_bytes());
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&storage_offset.to_be_bytes());
    for (name_id, length, offset) in records {
        out.extend_from_slice(&3_u16.to_be_bytes());
        out.extend_from_slice(&1_u16.to_be_bytes());
        out.extend_from_slice(&0x0409_u16.to_be_bytes());
        out.extend_from_slice(&name_id.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(&offset.to_be_bytes());
    }
    out.extend_from_slice(&string_storage);
    out
}

/// Builds a minimal OpenType `cmap` table with a single format-4 subtable mapping sorted BMP
/// `(codepoint, glyph_id)` single-codepoint segments.
pub fn build_format4_cmap(mappings: &[(u16, u16)]) -> Vec<u8> {
    let mut segments: Vec<(u16, u16)> = mappings.to_vec();
    segments.sort_by_key(|(cp, _)| *cp);
    segments.push((0xFFFF, 0));

    let seg_count = to_u16(segments.len());
    let seg_count_x2 = seg_count * 2;
    let entry_selector = to_u16(usize::try_from(seg_count.ilog2()).unwrap_or(0));
    let search_range = (1_u16 << entry_selector) * 2;
    let range_shift = seg_count_x2 - search_range;

    let mut subtable = Vec::new();
    subtable.extend_from_slice(&4_u16.to_be_bytes());
    subtable.extend_from_slice(&0_u16.to_be_bytes());
    subtable.extend_from_slice(&0_u16.to_be_bytes());
    subtable.extend_from_slice(&seg_count_x2.to_be_bytes());
    subtable.extend_from_slice(&search_range.to_be_bytes());
    subtable.extend_from_slice(&entry_selector.to_be_bytes());
    subtable.extend_from_slice(&range_shift.to_be_bytes());

    for (cp, _) in &segments {
        subtable.extend_from_slice(&cp.to_be_bytes());
    }
    subtable.extend_from_slice(&0_u16.to_be_bytes());
    for (cp, _) in &segments {
        subtable.extend_from_slice(&cp.to_be_bytes());
    }
    for &(cp, gid) in &segments {
        let delta = if cp == 0xFFFF {
            1_u16
        } else {
            gid.wrapping_sub(cp)
        };
        subtable.extend_from_slice(&delta.to_be_bytes());
    }
    for _ in &segments {
        subtable.extend_from_slice(&0_u16.to_be_bytes());
    }

    let subtable_len = to_u16(subtable.len());
    subtable[2..4].copy_from_slice(&subtable_len.to_be_bytes());

    let mut cmap = Vec::with_capacity(12 + subtable.len());
    cmap.extend_from_slice(&0_u16.to_be_bytes());
    cmap.extend_from_slice(&1_u16.to_be_bytes());
    cmap.extend_from_slice(&3_u16.to_be_bytes());
    cmap.extend_from_slice(&1_u16.to_be_bytes());
    cmap.extend_from_slice(&12_u32.to_be_bytes());
    cmap.extend_from_slice(&subtable);
    cmap
}

pub const VARIATION_TABLE_TAGS: &[[u8; 4]] = &[
    *b"fvar", *b"gvar", *b"HVAR", *b"MVAR", *b"VVAR", *b"avar", *b"STAT", *b"cvar",
];

/// Strips all OpenType variation tables (`fvar`, `gvar`, `HVAR`, `MVAR`, `VVAR`, `avar`, `STAT`,
/// `cvar`) so derived static or synthetic variable fixtures carry no stale multi-axis tables.
pub fn strip_variation_tables(tables: &mut Vec<SfntTable>) {
    tables.retain(|(tag, _)| !VARIATION_TABLE_TAGS.contains(tag));
}

pub struct StaticTtfSpec<'a> {
    pub base_bytes: &'a [u8],
    /// Optional `(family, subfamily, postscript)` replacement for the `name` table.
    pub rename: Option<(&'a str, &'a str, &'a str)>,
    /// Optional `OS/2.usWeightClass` override (also synchronizes `OS/2.fsSelection` and
    /// `head.macStyle` bold/regular flags).
    pub os2_weight: Option<u16>,
}

/// Builds a hermetic static TrueType font by stripping all variation tables, optionally renaming
/// the `name` table, and optionally overriding `OS/2.usWeightClass`.
pub fn build_static_ttf(spec: &StaticTtfSpec<'_>) -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(spec.base_bytes);
    strip_variation_tables(&mut tables);

    if let Some((family, subfamily, postscript)) = spec.rename {
        tables.retain(|(tag, _)| tag != b"name");
        tables.push((
            *b"name",
            build_utf16_name_table(family, subfamily, postscript),
        ));
    }

    if let Some(weight) = spec.os2_weight {
        for (tag, data) in &mut tables {
            if tag == b"OS/2" && data.len() >= 64 {
                data[4..6].copy_from_slice(&weight.to_be_bytes());
                let mut fs_selection = read_be_u16(data, 62);
                fs_selection &= !(0x0020 | 0x0040); // clear BOLD and REGULAR
                if weight >= 700 {
                    fs_selection |= 0x0020;
                } else if fs_selection & 0x0001 == 0 {
                    fs_selection |= 0x0040;
                }
                data[62..64].copy_from_slice(&fs_selection.to_be_bytes());
            } else if tag == b"head" && data.len() >= 46 {
                let mut mac_style = read_be_u16(data, 44);
                if weight >= 700 {
                    mac_style |= 0x0001;
                } else {
                    mac_style &= !0x0001;
                }
                data[44..46].copy_from_slice(&mac_style.to_be_bytes());
            }
        }
    }

    build_sfnt(version, tables)
}

pub fn build_synthetic_cjk_font() -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[2].bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Test CJK", "Regular", "TestCJK-Regular"),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[
            (0x4E2D, 4), // 中
            (0x6587, 5), // 文
            (0x6D4B, 6), // 测
            (0x8BD5, 7), // 试
        ]),
    ));
    build_sfnt(version, tables)
}

pub fn build_renamed_font(family: &str, postscript: &str) -> Vec<u8> {
    build_static_ttf(&StaticTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[2].bytes,
        rename: Some((family, "Regular", postscript)),
        os2_weight: None,
    })
}

#[derive(Clone, Copy)]
pub struct VariableAxisSpec {
    pub tag: [u8; 4],
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

pub struct VariableTtfSpec<'a> {
    pub base_bytes: &'a [u8],
    pub family: &'a str,
    pub postscript: &'a str,
    pub os2_weight: Option<u16>,
    pub axes: &'a [VariableAxisSpec],
    /// Advance width delta (font units) at normalized `+1.0` on `wght` axis.
    pub wght_advance_delta: i16,
    /// Outline X-expansion delta (font units) on right-half outline points at `wght` `+1.0`.
    pub wght_outline_dx: i16,
    /// Outline X-shear (font units per 1000 Y) on `ital` (`+1.0`) or `slnt` (`-1.0`).
    pub slant_shear_dx: i16,
    /// Optional `MVAR` `cpht` delta (font units) at normalized `+1.0` on `wght` (or `opsz` if `wght` is absent).
    pub mvar_cpht_delta: Option<i16>,
}

fn fixed_16_16(value: f32) -> [u8; 4] {
    let raw = (f64::from(value) * 65536.0).round() as i32;
    raw.to_be_bytes()
}

fn f2dot14(value: f32) -> i16 {
    (value * 16384.0).round().clamp(-32768.0, 32767.0) as i16
}

fn build_fvar_table(axes: &[VariableAxisSpec]) -> Vec<u8> {
    let axis_count = to_u16(axes.len());
    let mut fvar = Vec::with_capacity(16 + axes.len() * 20);
    fvar.extend_from_slice(&1_u16.to_be_bytes());
    fvar.extend_from_slice(&0_u16.to_be_bytes());
    fvar.extend_from_slice(&16_u16.to_be_bytes());
    fvar.extend_from_slice(&2_u16.to_be_bytes());
    fvar.extend_from_slice(&axis_count.to_be_bytes());
    fvar.extend_from_slice(&20_u16.to_be_bytes());
    fvar.extend_from_slice(&0_u16.to_be_bytes());
    fvar.extend_from_slice(&(axis_count * 4 + 4).to_be_bytes());
    for axis in axes {
        fvar.extend_from_slice(&axis.tag);
        fvar.extend_from_slice(&fixed_16_16(axis.min));
        fvar.extend_from_slice(&fixed_16_16(axis.default));
        fvar.extend_from_slice(&fixed_16_16(axis.max));
        fvar.extend_from_slice(&0_u16.to_be_bytes());
        fvar.extend_from_slice(&256_u16.to_be_bytes());
    }
    fvar
}

/// Builds a Format 1 `ItemVariationStore` with `regions` (each `[start, peak, end]` per axis in `F2Dot14`)
/// and 16-bit signed delta rows.
fn build_item_variation_store(
    axis_count: u16,
    regions: &[Vec<(i16, i16, i16)>],
    rows: &[Vec<i16>],
) -> Vec<u8> {
    let region_count = to_u16(regions.len());
    let mut region_list = Vec::new();
    region_list.extend_from_slice(&axis_count.to_be_bytes());
    region_list.extend_from_slice(&region_count.to_be_bytes());
    for region in regions {
        assert_eq!(region.len(), usize::from(axis_count));
        for &(start, peak, end) in region {
            region_list.extend_from_slice(&start.to_be_bytes());
            region_list.extend_from_slice(&peak.to_be_bytes());
            region_list.extend_from_slice(&end.to_be_bytes());
        }
    }

    let mut var_data = Vec::new();
    var_data.extend_from_slice(&to_u16(rows.len()).to_be_bytes()); // itemCount
    var_data.extend_from_slice(&region_count.to_be_bytes()); // wordDeltaCount (all i16)
    var_data.extend_from_slice(&region_count.to_be_bytes()); // regionIndexCount
    for idx in 0..region_count {
        var_data.extend_from_slice(&idx.to_be_bytes());
    }
    for row in rows {
        assert_eq!(row.len(), usize::from(region_count));
        for &delta in row {
            var_data.extend_from_slice(&delta.to_be_bytes());
        }
    }

    let region_list_offset = 12_u32;
    let var_data_offset = region_list_offset + to_u32(region_list.len());
    let mut ivs = Vec::with_capacity(12 + region_list.len() + var_data.len());
    ivs.extend_from_slice(&1_u16.to_be_bytes()); // format
    ivs.extend_from_slice(&region_list_offset.to_be_bytes());
    ivs.extend_from_slice(&1_u16.to_be_bytes()); // itemVariationDataCount
    ivs.extend_from_slice(&var_data_offset.to_be_bytes());
    ivs.extend_from_slice(&region_list);
    ivs.extend_from_slice(&var_data);
    ivs
}

/// Builds an `HVAR` table applying a uniform advance-width delta to all glyphs at `wght` `+1.0`.
fn build_uniform_hvar(axis_count: u16, wght_axis_idx: usize, advance_delta: i16) -> Vec<u8> {
    let mut region = vec![(0_i16, 0_i16, 0_i16); usize::from(axis_count)];
    region[wght_axis_idx] = (0, f2dot14(1.0), f2dot14(1.0));
    let ivs = build_item_variation_store(axis_count, &[region], &[vec![advance_delta]]);

    // Format 0 DeltaSetIndexMap mapping every glyph ID to (outer=0, inner=0).
    let map = [0x00_u8, 0x00, 0x00, 0x01, 0x00];
    let ivs_offset = 20_u32;
    let map_offset = ivs_offset + to_u32(ivs.len());

    let mut hvar = Vec::with_capacity(20 + ivs.len() + map.len());
    hvar.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    hvar.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    hvar.extend_from_slice(&ivs_offset.to_be_bytes());
    hvar.extend_from_slice(&map_offset.to_be_bytes()); // advanceWidthMappingOffset
    hvar.extend_from_slice(&0_u32.to_be_bytes()); // lsbMappingOffset
    hvar.extend_from_slice(&0_u32.to_be_bytes()); // rsbMappingOffset
    hvar.extend_from_slice(&ivs);
    hvar.extend_from_slice(&map);
    hvar
}

/// Builds an `MVAR` table with a single `cpht` metric delta on `wght` `+1.0`.
fn build_mvar_cpht(axis_count: u16, wght_axis_idx: usize, cpht_delta: i16) -> Vec<u8> {
    let mut region = vec![(0_i16, 0_i16, 0_i16); usize::from(axis_count)];
    region[wght_axis_idx] = (0, f2dot14(1.0), f2dot14(1.0));
    let ivs = build_item_variation_store(axis_count, &[region], &[vec![cpht_delta]]);

    let mut mvar = Vec::with_capacity(12 + 8 + ivs.len());
    mvar.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    mvar.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    mvar.extend_from_slice(&0_u16.to_be_bytes()); // reserved
    mvar.extend_from_slice(&8_u16.to_be_bytes()); // valueRecordSize
    mvar.extend_from_slice(&1_u16.to_be_bytes()); // valueRecordCount
    mvar.extend_from_slice(&20_u16.to_be_bytes()); // itemVariationStoreOffset
    mvar.extend_from_slice(b"cpht");
    mvar.extend_from_slice(&0_u16.to_be_bytes()); // deltaSetOuterIndex
    mvar.extend_from_slice(&0_u16.to_be_bytes()); // deltaSetInnerIndex
    mvar.extend_from_slice(&ivs);
    mvar
}

fn encode_packed_deltas(deltas: &[i16], out: &mut Vec<u8>) {
    let mut idx = 0_usize;
    while idx < deltas.len() {
        let chunk_end = (idx + 64).min(deltas.len());
        let chunk = &deltas[idx..chunk_end];
        if chunk.iter().all(|&d| d == 0) {
            let count = u8::try_from(chunk.len() - 1).unwrap_or(0);
            out.push(0x80 | count);
        } else {
            let count = u8::try_from(chunk.len() - 1).unwrap_or(0);
            out.push(0x40 | count);
            for &d in chunk {
                out.extend_from_slice(&d.to_be_bytes());
            }
        }
        idx = chunk_end;
    }
}

fn build_gvar_table(spec: &VariableTtfSpec<'_>) -> Vec<u8> {
    let Ok(font_ref) = FontRef::from_index(spec.base_bytes, 0) else {
        panic!("base font must parse via skrifa");
    };
    let Ok(maxp) = font_ref.maxp() else {
        panic!("base font must have maxp");
    };
    let Ok(loca) = font_ref.loca(None) else {
        panic!("base font must have loca");
    };
    let Ok(glyf) = font_ref.glyf() else {
        panic!("base font must have glyf");
    };

    let num_glyphs = maxp.num_glyphs();
    let axis_count = to_u16(spec.axes.len());

    #[derive(Clone, Copy)]
    enum TupleKind {
        Wght,
        Slant,
    }

    let mut shared_tuples: Vec<(TupleKind, Vec<i16>)> = Vec::new();
    for (axis_idx, axis) in spec.axes.iter().enumerate() {
        if axis.tag == *b"wght" && (spec.wght_outline_dx != 0 || spec.wght_advance_delta != 0) {
            let mut coords = vec![0_i16; spec.axes.len()];
            coords[axis_idx] = f2dot14(1.0);
            shared_tuples.push((TupleKind::Wght, coords));
        } else if axis.tag == *b"ital" && spec.slant_shear_dx != 0 {
            let mut coords = vec![0_i16; spec.axes.len()];
            coords[axis_idx] = f2dot14(1.0);
            shared_tuples.push((TupleKind::Slant, coords));
        } else if axis.tag == *b"slnt" && spec.slant_shear_dx != 0 {
            let mut coords = vec![0_i16; spec.axes.len()];
            coords[axis_idx] = f2dot14(-1.0);
            shared_tuples.push((TupleKind::Slant, coords));
        }
    }

    let mut glyph_offsets: Vec<u32> = Vec::with_capacity(usize::from(num_glyphs) + 1);
    let mut glyph_data = Vec::new();
    let mut points_buf: Vec<RawPoint<i32>> = Vec::new();
    let mut flags_buf: Vec<PointFlags> = Vec::new();

    for gid in 0..num_glyphs {
        glyph_offsets.push(to_u32(glyph_data.len()));
        if shared_tuples.is_empty() {
            continue;
        }
        let Ok(Some(Glyph::Simple(simple))) = loca.get_glyf(GlyphId::from(gid), &glyf) else {
            continue;
        };
        let n_pts = simple.num_points();
        if n_pts == 0 {
            continue;
        }
        points_buf.clear();
        points_buf.resize(n_pts, RawPoint::default());
        flags_buf.clear();
        flags_buf.resize(n_pts, PointFlags::default());
        if simple
            .read_points_fast(&mut points_buf, &mut flags_buf)
            .is_err()
        {
            continue;
        }

        let total_pts = n_pts + 4;
        let mid_x = (i32::from(simple.x_min()) + i32::from(simple.x_max())) / 2;
        let mut tuple_payloads: Vec<(u16, Vec<u8>)> = Vec::with_capacity(shared_tuples.len());

        for (tuple_idx, (kind, _)) in shared_tuples.iter().enumerate() {
            let mut dx = vec![0_i16; total_pts];
            let dy = vec![0_i16; total_pts];
            match kind {
                TupleKind::Wght => {
                    for (pt_idx, pt) in points_buf.iter().enumerate() {
                        if pt.x > mid_x {
                            dx[pt_idx] = spec.wght_outline_dx;
                        }
                    }
                    dx[n_pts + 1] = spec.wght_advance_delta;
                }
                TupleKind::Slant => {
                    for (pt_idx, pt) in points_buf.iter().enumerate() {
                        dx[pt_idx] = ((pt.y * i32::from(spec.slant_shear_dx)) / 1000)
                            .clamp(-300, 300) as i16;
                    }
                }
            }
            let mut serialized = Vec::new();
            encode_packed_deltas(&dx, &mut serialized);
            encode_packed_deltas(&dy, &mut serialized);
            tuple_payloads.push((to_u16(tuple_idx), serialized));
        }

        // GlyphVariationData: SHARED_POINT_NUMBERS (0x8000 | count), dataOffset, headers, [0x00], deltas.
        let tuple_count = to_u16(tuple_payloads.len());
        let data_offset = to_u16(4 + tuple_payloads.len() * 4);
        glyph_data.extend_from_slice(&(0x8000_u16 | tuple_count).to_be_bytes());
        glyph_data.extend_from_slice(&data_offset.to_be_bytes());
        for (shared_idx, payload) in &tuple_payloads {
            glyph_data.extend_from_slice(&to_u16(payload.len()).to_be_bytes());
            glyph_data.extend_from_slice(&shared_idx.to_be_bytes());
        }
        glyph_data.push(0x00); // shared point numbers: all points
        for (_, payload) in &tuple_payloads {
            glyph_data.extend_from_slice(payload);
        }
        while !glyph_data.len().is_multiple_of(2) {
            glyph_data.push(0);
        }
    }
    glyph_offsets.push(to_u32(glyph_data.len()));

    let shared_tuple_count = to_u16(shared_tuples.len());
    let shared_tuples_offset = 20_u32 + to_u32(glyph_offsets.len() * 4);
    let shared_tuples_bytes = usize::from(shared_tuple_count) * usize::from(axis_count) * 2;
    let glyph_data_array_offset = shared_tuples_offset + to_u32(shared_tuples_bytes);

    let mut gvar = Vec::with_capacity(to_usize(glyph_data_array_offset) + glyph_data.len());
    gvar.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    gvar.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    gvar.extend_from_slice(&axis_count.to_be_bytes());
    gvar.extend_from_slice(&shared_tuple_count.to_be_bytes());
    gvar.extend_from_slice(&shared_tuples_offset.to_be_bytes());
    gvar.extend_from_slice(&num_glyphs.to_be_bytes());
    gvar.extend_from_slice(&1_u16.to_be_bytes()); // flags: 32-bit offsets
    gvar.extend_from_slice(&glyph_data_array_offset.to_be_bytes());
    for off in glyph_offsets {
        gvar.extend_from_slice(&off.to_be_bytes());
    }
    for (_, coords) in &shared_tuples {
        for &c in coords {
            gvar.extend_from_slice(&c.to_be_bytes());
        }
    }
    gvar.extend_from_slice(&glyph_data);
    gvar
}

/// Builds a hermetic TrueType variable font (`fvar` + `gvar` + `HVAR` + optional `MVAR`).
pub fn build_variable_ttf(spec: &VariableTtfSpec<'_>) -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(spec.base_bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name");

    if let Some(weight) = spec.os2_weight {
        for (tag, data) in &mut tables {
            if tag == b"OS/2" && data.len() >= 6 {
                data[4..6].copy_from_slice(&weight.to_be_bytes());
            }
        }
    }

    tables.push((
        *b"name",
        build_utf16_name_table(spec.family, "Regular", spec.postscript),
    ));
    tables.push((*b"fvar", build_fvar_table(spec.axes)));
    tables.push((*b"gvar", build_gvar_table(spec)));

    let axis_count = to_u16(spec.axes.len());
    if let Some(wght_idx) = spec.axes.iter().position(|axis| axis.tag == *b"wght")
        && spec.wght_advance_delta != 0
    {
        tables.push((
            *b"HVAR",
            build_uniform_hvar(axis_count, wght_idx, spec.wght_advance_delta),
        ));
    }
    if let Some(cpht_delta) = spec.mvar_cpht_delta
        && let Some(axis_idx) = spec
            .axes
            .iter()
            .position(|axis| axis.tag == *b"wght")
            .or_else(|| spec.axes.iter().position(|axis| axis.tag == *b"opsz"))
    {
        tables.push((*b"MVAR", build_mvar_cpht(axis_count, axis_idx, cpht_delta)));
    }

    build_sfnt(version, tables)
}

fn cff2_encode_int32(value: i32, out: &mut Vec<u8>) {
    out.push(29);
    out.extend_from_slice(&value.to_be_bytes());
}

fn cff2_encode_cs_int(value: i32, out: &mut Vec<u8>) {
    if (-107..=107).contains(&value) {
        out.push((value + 139) as u8);
    } else if (-32768..=32767).contains(&value) {
        out.push(28);
        out.extend_from_slice(&(value as i16).to_be_bytes());
    } else {
        panic!("CFF2 charstring int {value} out of i16 range");
    }
}

fn build_cff2_index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&to_u32(items.len()).to_be_bytes());
    if items.is_empty() {
        return out;
    }
    // Use 4-byte offsets for simplicity and zero overflow risk.
    out.push(4);
    let mut offset = 1_u32;
    out.extend_from_slice(&offset.to_be_bytes());
    for item in items {
        offset += to_u32(item.len());
        out.extend_from_slice(&offset.to_be_bytes());
    }
    for item in items {
        out.extend_from_slice(item);
    }
    out
}

/// Builds a CFF2 CharString rectangle whose width varies via the CFF2 `blend` operator (`16`).
fn build_cff2_variable_rect_cs(x: i32, y: i32, w: i32, w_delta: i32, h: i32) -> Vec<u8> {
    let mut cs = Vec::new();
    // Move to (x, y)
    cff2_encode_cs_int(x, &mut cs);
    cff2_encode_cs_int(y, &mut cs);
    cs.push(21); // rmoveto
    // Right edge: +w + blend(w_delta)
    cff2_encode_cs_int(w, &mut cs);
    cff2_encode_cs_int(w_delta, &mut cs);
    cff2_encode_cs_int(1, &mut cs);
    cs.push(16); // blend
    cs.push(6); // hlineto
    // Up edge: +h
    cff2_encode_cs_int(h, &mut cs);
    cs.push(7); // vlineto
    // Left edge: -(w + blend(w_delta))
    cff2_encode_cs_int(-w, &mut cs);
    cff2_encode_cs_int(-w_delta, &mut cs);
    cff2_encode_cs_int(1, &mut cs);
    cs.push(16); // blend
    cs.push(6); // hlineto
    // Close back down: -h
    cff2_encode_cs_int(-h, &mut cs);
    cs.push(7); // vlineto
    cs
}

/// Builds a valid OpenType `CFF2` variable `.otf` (`OTTO`) with `wght` `100..=900` (default `400`),
/// varying both CFF2 outlines (via `blend`) and horizontal advances (`HVAR`).
pub fn build_variable_cff2_otf(family: &str, postscript: &str) -> Vec<u8> {
    let (_, base_tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[2].bytes);
    let mut tables: Vec<SfntTable> = Vec::new();

    // Keep base `head`, `hhea`, `OS/2`, adjusting `hhea.numberOfHMetrics` for 4 glyphs.
    for (tag, mut data) in base_tables {
        match &tag {
            b"head" => tables.push((tag, data)),
            b"hhea" => {
                if data.len() >= 36 {
                    data[34..36].copy_from_slice(&4_u16.to_be_bytes());
                }
                tables.push((tag, data));
            }
            b"OS/2" => {
                if data.len() >= 6 {
                    data[4..6].copy_from_slice(&400_u16.to_be_bytes());
                }
                tables.push((tag, data));
            }
            _ => {}
        }
    }

    // 4 glyphs: 0=.notdef, 1=' ' (space), 2='A', 3='B'
    let num_glyphs: u16 = 4;
    let mut maxp = Vec::with_capacity(6);
    maxp.extend_from_slice(&[0x00, 0x00, 0x50, 0x00]); // version 0.5 (CFF/CFF2)
    maxp.extend_from_slice(&num_glyphs.to_be_bytes());
    tables.push((*b"maxp", maxp));

    // `post` format 3.0 (32 bytes, no glyph names required).
    let mut post = vec![0_u8; 32];
    post[0..4].copy_from_slice(&[0x00, 0x03, 0x00, 0x00]);
    tables.push((*b"post", post));

    // `hmtx`: 4 longHorMetric entries (advanceWidth=600, lsb=50; space=400, lsb=0).
    let mut hmtx = Vec::with_capacity(16);
    for (adv, lsb) in [(600_u16, 50_i16), (400, 0), (600, 50), (620, 50)] {
        hmtx.extend_from_slice(&adv.to_be_bytes());
        hmtx.extend_from_slice(&lsb.to_be_bytes());
    }
    tables.push((*b"hmtx", hmtx));

    tables.push((
        *b"name",
        build_utf16_name_table(family, "Regular", postscript),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[(0x0020, 1), (0x0041, 2), (0x0042, 3)]),
    ));

    let axes = [VariableAxisSpec {
        tag: *b"wght",
        min: 100.0,
        default: 400.0,
        max: 900.0,
    }];
    tables.push((*b"fvar", build_fvar_table(&axes)));
    tables.push((*b"HVAR", build_uniform_hvar(1, 0, 180)));

    // Build CFF2 table:
    // Header (5B) + Top DICT (19B) + Global Subr INDEX (4B) + VariationStore + Private DICT + FDArray + CharStrings.
    let ivs = build_item_variation_store(1, &[vec![(0, f2dot14(1.0), f2dot14(1.0))]], &[vec![150]]);
    let mut vstore = Vec::with_capacity(2 + ivs.len());
    vstore.extend_from_slice(&to_u16(ivs.len()).to_be_bytes());
    vstore.extend_from_slice(&ivs);

    // Private DICT: `vsindex = 0` (`139`, op `22`) -> 2 bytes.
    let private_dict = vec![139_u8, 22];

    let charstrings = build_cff2_index(&[
        build_cff2_variable_rect_cs(50, 0, 500, 150, 700), // gid 0 (.notdef)
        Vec::new(),                                        // gid 1 (' ')
        build_cff2_variable_rect_cs(50, 0, 480, 160, 700), // gid 2 ('A')
        build_cff2_variable_rect_cs(50, 0, 500, 160, 680), // gid 3 ('B')
    ]);

    // Fixed-size Top DICT: 5B int + op 17 (6B) + 5B int + op 12 36 (7B) + 5B int + op 24 (6B) = 19 bytes.
    let top_dict_len = 19_usize;
    let header_len = 5_usize;
    let global_subr_len = 4_usize; // empty CFF2 INDEX: u32 count = 0

    let vstore_offset = header_len + top_dict_len + global_subr_len;
    let private_offset = vstore_offset + vstore.len();
    let fdarray_offset = private_offset + private_dict.len();

    let mut font_dict = Vec::new();
    cff2_encode_int32(private_dict.len() as i32, &mut font_dict);
    cff2_encode_int32(private_offset as i32, &mut font_dict);
    font_dict.push(18); // Private operator
    let fdarray = build_cff2_index(&[font_dict]);

    let charstrings_offset = fdarray_offset + fdarray.len();

    let mut top_dict = Vec::with_capacity(top_dict_len);
    cff2_encode_int32(charstrings_offset as i32, &mut top_dict);
    top_dict.push(17); // CharStrings
    cff2_encode_int32(fdarray_offset as i32, &mut top_dict);
    top_dict.push(12);
    top_dict.push(36); // FDArray
    cff2_encode_int32(vstore_offset as i32, &mut top_dict);
    top_dict.push(24); // vstore
    assert_eq!(top_dict.len(), top_dict_len);

    let mut cff2 = Vec::new();
    cff2.push(2); // majorVersion
    cff2.push(0); // minorVersion
    cff2.push(5); // headerSize
    cff2.extend_from_slice(&to_u16(top_dict.len()).to_be_bytes());
    cff2.extend_from_slice(&top_dict);
    cff2.extend_from_slice(&0_u32.to_be_bytes()); // empty Global Subr INDEX
    cff2.extend_from_slice(&vstore);
    cff2.extend_from_slice(&private_dict);
    cff2.extend_from_slice(&fdarray);
    cff2.extend_from_slice(&charstrings);

    tables.push((*b"CFF2", cff2));
    build_sfnt(*b"OTTO", tables)
}
