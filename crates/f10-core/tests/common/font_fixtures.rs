//! Shared hermetic SFNT / TTC test font fixture builders (zero `unwrap`/`expect` for integration-test clippy parity).

use f10_fonts::DEFAULT_LATIN_FONTS;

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

pub fn build_synthetic_cjk_font() -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[6].bytes);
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
    let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[6].bytes);
    tables.retain(|(tag, _)| tag != b"name");
    tables.push((
        *b"name",
        build_utf16_name_table(family, "Regular", postscript),
    ));
    build_sfnt(version, tables)
}
