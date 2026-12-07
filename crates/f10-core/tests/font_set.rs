//! Public contract integration tests for `f10_core::FontSet` (Scenarios 3–7).

use std::sync::Arc;
use std::thread;

use f10_core::{ErrorCode, F10Error, FontAxisInfo, FontBytes, FontFaceInfo, FontSet, FontSlant};
use f10_fonts::DEFAULT_LATIN_FONTS;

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

fn read_tag(bytes: &[u8], offset: usize) -> [u8; 4] {
    [
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]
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

/// Packs static SFNT faces into a valid v1 OpenType `.ttc` collection in memory.
fn pack_ttc(faces: &[&[u8]]) -> Vec<u8> {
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
                panic!("TTC table offset overflow");
            };
            out[rec_offset + 8..rec_offset + 12].copy_from_slice(&patched.to_be_bytes());
        }
    }
    out
}

/// Encodes a signed `f32` as OpenType `Fixed` 16.16 big-endian bytes.
fn fixed_16_16(value: f32) -> [u8; 4] {
    let raw = (f64::from(value) * 65536.0).round() as i32;
    raw.to_be_bytes()
}

/// Builds a raw OpenType `fvar` v1.0 table with the given `(tag, min, default, max)` axis records.
fn build_fvar_table(axes: &[([u8; 4], f32, f32, f32)]) -> Vec<u8> {
    let axis_count = u16::try_from(axes.len()).unwrap_or_else(|_| panic!("too many axes"));
    let mut fvar = Vec::with_capacity(16 + axes.len() * 20);
    fvar.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    fvar.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    fvar.extend_from_slice(&16_u16.to_be_bytes()); // axesArrayOffset
    fvar.extend_from_slice(&2_u16.to_be_bytes()); // reserved
    fvar.extend_from_slice(&axis_count.to_be_bytes()); // axisCount
    fvar.extend_from_slice(&20_u16.to_be_bytes()); // axisSize
    fvar.extend_from_slice(&0_u16.to_be_bytes()); // instanceCount
    fvar.extend_from_slice(&(axis_count * 4 + 4).to_be_bytes()); // instanceSize
    for &(tag, min, default, max) in axes {
        fvar.extend_from_slice(&tag);
        fvar.extend_from_slice(&fixed_16_16(min));
        fvar.extend_from_slice(&fixed_16_16(default));
        fvar.extend_from_slice(&fixed_16_16(max));
        fvar.extend_from_slice(&0_u16.to_be_bytes()); // flags
        fvar.extend_from_slice(&256_u16.to_be_bytes()); // axisNameID
    }
    fvar
}

type SfntTable = ([u8; 4], Vec<u8>);

const VARIATION_TABLE_TAGS: &[[u8; 4]] = &[
    *b"fvar", *b"gvar", *b"HVAR", *b"MVAR", *b"VVAR", *b"avar", *b"STAT", *b"cvar",
];

/// Rebuilds an SFNT font buffer from a sorted table list with recomputed table checksums and
/// `head.checkSumAdjustment`.
fn rebuild_sfnt(sfnt_version: [u8; 4], mut tables: Vec<SfntTable>) -> Vec<u8> {
    tables.sort_by_key(|(tag, _)| *tag);

    let Ok(new_num_tables) = u16::try_from(tables.len()) else {
        panic!("table count exceeds u16::MAX");
    };
    let Ok(entry_selector) = u16::try_from(new_num_tables.ilog2()) else {
        panic!("entry_selector exceeds u16::MAX");
    };
    let search_range = (1_u16 << entry_selector) * 16;
    let range_shift = new_num_tables * 16 - search_range;

    let mut out = Vec::new();
    out.extend_from_slice(&sfnt_version);
    out.extend_from_slice(&new_num_tables.to_be_bytes());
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

/// Reads an SFNT font's tables while stripping all OpenType variation tables (`fvar`, `gvar`,
/// `HVAR`, `MVAR`, `VVAR`, `avar`, `STAT`, `cvar`).
fn read_static_tables(font_bytes: &[u8]) -> ([u8; 4], Vec<SfntTable>) {
    let sfnt_version = read_tag(font_bytes, 0);
    let num_tables = usize::from(read_be_u16(font_bytes, 4));
    let mut tables: Vec<SfntTable> = Vec::with_capacity(num_tables);
    for idx in 0..num_tables {
        let rec = 12 + idx * 16;
        let tag = read_tag(font_bytes, rec);
        let offset = to_usize(read_be_u32(font_bytes, rec + 8));
        let length = to_usize(read_be_u32(font_bytes, rec + 12));
        if !VARIATION_TABLE_TAGS.contains(&tag) {
            tables.push((tag, font_bytes[offset..offset + length].to_vec()));
        }
    }
    (sfnt_version, tables)
}

/// Strips all OpenType variation tables (`fvar`, `gvar`, `HVAR`, `MVAR`, `VVAR`, `avar`, `STAT`,
/// `cvar`) to produce a clean static SFNT font.
fn strip_to_static_ttf(font_bytes: &[u8]) -> Vec<u8> {
    let (sfnt_version, tables) = read_static_tables(font_bytes);
    rebuild_sfnt(sfnt_version, tables)
}

/// Strips existing variation tables and rebuilds an SFNT font buffer with a raw `fvar` table.
fn inject_raw_fvar(font_bytes: &[u8], fvar: Vec<u8>) -> Vec<u8> {
    let (sfnt_version, mut tables) = read_static_tables(font_bytes);
    tables.push((*b"fvar", fvar));
    rebuild_sfnt(sfnt_version, tables)
}

/// Rebuilds an SFNT font buffer with an additional OpenType `fvar` table declaring a `wght` axis.
fn inject_fvar_wght(font_bytes: &[u8]) -> Vec<u8> {
    inject_raw_fvar(
        font_bytes,
        build_fvar_table(&[(*b"wght", 100.0, 400.0, 900.0)]),
    )
}

/// Replaces ASCII `needle` with equal-length `replacement` inside the `name` table's UTF-16BE
/// and ASCII records, preserving table directory offsets.
fn replace_ascii_in_name_table(font_bytes: &[u8], needle: &str, replacement: &str) -> Vec<u8> {
    assert_eq!(needle.len(), replacement.len());
    let mut out = font_bytes.to_vec();
    let num_tables = usize::from(read_be_u16(&out, 4));
    for idx in 0..num_tables {
        let rec = 12 + idx * 16;
        if &out[rec..rec + 4] == b"name" {
            let offset = to_usize(read_be_u32(&out, rec + 8));
            let length = to_usize(read_be_u32(&out, rec + 12));
            let table = &mut out[offset..offset + length];

            // Patch single-byte ASCII occurrences.
            let needle_ascii = needle.as_bytes();
            let repl_ascii = replacement.as_bytes();
            let mut pos = 0;
            while pos + needle_ascii.len() <= table.len() {
                if &table[pos..pos + needle_ascii.len()] == needle_ascii {
                    table[pos..pos + repl_ascii.len()].copy_from_slice(repl_ascii);
                    pos += repl_ascii.len();
                } else {
                    pos += 1;
                }
            }

            // Patch UTF-16BE occurrences (Windows/Unicode OpenType name records).
            let needle_utf16: Vec<u8> = needle.encode_utf16().flat_map(u16::to_be_bytes).collect();
            let repl_utf16: Vec<u8> = replacement
                .encode_utf16()
                .flat_map(u16::to_be_bytes)
                .collect();
            let mut pos16 = 0;
            while pos16 + needle_utf16.len() <= table.len() {
                if &table[pos16..pos16 + needle_utf16.len()] == needle_utf16.as_slice() {
                    table[pos16..pos16 + repl_utf16.len()].copy_from_slice(&repl_utf16);
                    pos16 += repl_utf16.len();
                } else {
                    pos16 += 1;
                }
            }
            break;
        }
    }
    out
}

#[test]
fn scenario_3_empty_font_set_has_zero_os_fonts() {
    let font_set = FontSet::new();
    assert_eq!(font_set.blob_count(), 0);
    assert_eq!(font_set.face_count(), 0);
    assert!(font_set.faces().is_empty());
    assert_eq!(font_set.family_names().count(), 0);

    for os_family in [
        "Arial",
        "DejaVu Sans",
        "Liberation Sans",
        "Noto Sans",
        "Helvetica",
    ] {
        assert!(!font_set.has_family(os_family));
        assert_eq!(font_set.family_faces(os_family), None);
    }

    let default_set = FontSet::default();
    assert_eq!(default_set.blob_count(), 0);
    assert_eq!(default_set.face_count(), 0);
}

#[test]
fn scenario_4_bundled_latin_fonts_registration_and_typographic_families() {
    let mut font_set = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        let added = font_set.register(bundled.bytes).unwrap();
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].family, bundled.family);
    }

    assert_eq!(font_set.blob_count(), 6);
    assert_eq!(font_set.face_count(), 6);

    let families: Vec<&str> = font_set.family_names().collect();
    assert_eq!(
        families,
        vec!["Instrument Sans", "JetBrains Mono", "Newsreader"]
    );

    assert!(font_set.has_family("Instrument Sans"));
    assert!(font_set.has_family("instrument sans"));
    assert!(font_set.has_family("INSTRUMENT SANS"));
    assert!(font_set.has_family("JetBrains Mono"));
    assert!(font_set.has_family("jetbrains mono"));
    assert!(font_set.has_family("Newsreader"));
    assert!(font_set.has_family("newsreader"));
    assert!(!font_set.has_family("Nonexistent Family"));

    let expected_instrument_axes = vec![
        FontAxisInfo {
            tag: "wdth".to_owned(),
            min: 75.0,
            default: 100.0,
            max: 100.0,
        },
        FontAxisInfo {
            tag: "wght".to_owned(),
            min: 400.0,
            default: 400.0,
            max: 700.0,
        },
    ];
    let instrument_ids = font_set.family_faces("instrument sans").unwrap();
    assert_eq!(instrument_ids.len(), 2);
    let instrument_styles: Vec<(u16, FontSlant)> = instrument_ids
        .iter()
        .map(|id| {
            let info = font_set.face(*id).unwrap();
            assert_eq!(info.family, "Instrument Sans");
            assert_eq!(info.face_index, 0);
            assert_eq!(info.axes, expected_instrument_axes);
            (info.weight, info.slant)
        })
        .collect();
    assert_eq!(
        instrument_styles,
        vec![(400, FontSlant::Normal), (400, FontSlant::Italic)]
    );

    let expected_mono_axes = vec![FontAxisInfo {
        tag: "wght".to_owned(),
        min: 100.0,
        default: 400.0,
        max: 800.0,
    }];
    let mono_ids = font_set.family_faces("JETBRAINS MONO").unwrap();
    assert_eq!(mono_ids.len(), 2);
    let mono_styles: Vec<(u16, FontSlant)> = mono_ids
        .iter()
        .map(|id| {
            let info = font_set.face(*id).unwrap();
            assert_eq!(info.family, "JetBrains Mono");
            assert_eq!(info.face_index, 0);
            assert_eq!(info.axes, expected_mono_axes);
            (info.weight, info.slant)
        })
        .collect();
    assert_eq!(
        mono_styles,
        vec![(400, FontSlant::Normal), (400, FontSlant::Italic)]
    );

    let expected_newsreader_axes = vec![
        FontAxisInfo {
            tag: "wght".to_owned(),
            min: 200.0,
            default: 400.0,
            max: 800.0,
        },
        FontAxisInfo {
            tag: "opsz".to_owned(),
            min: 6.0,
            default: 18.0,
            max: 72.0,
        },
    ];
    let newsreader_ids = font_set.family_faces("NEWSREADER").unwrap();
    assert_eq!(newsreader_ids.len(), 2);
    let newsreader_styles: Vec<(u16, FontSlant)> = newsreader_ids
        .iter()
        .map(|id| {
            let info = font_set.face(*id).unwrap();
            assert_eq!(info.family, "Newsreader");
            assert_eq!(info.face_index, 0);
            assert_eq!(info.axes, expected_newsreader_axes);
            (info.weight, info.slant)
        })
        .collect();
    assert_eq!(
        newsreader_styles,
        vec![(400, FontSlant::Normal), (400, FontSlant::Italic)]
    );

    for (idx, bundled) in DEFAULT_LATIN_FONTS.iter().enumerate() {
        let face = &font_set.faces()[idx];
        assert_eq!(face.id.as_usize(), idx);
        assert_eq!(face.blob_id.as_usize(), idx);
        assert_eq!(font_set.blob_bytes(face.blob_id), Some(bundled.bytes));
    }
}

#[test]
fn scenario_5_zero_copy_arc_sharing_and_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<FontSet>();
    assert_send_sync::<FontBytes>();

    let raw: Arc<[u8]> = Arc::from(DEFAULT_LATIN_FONTS[0].bytes);
    assert_eq!(Arc::strong_count(&raw), 1);

    let font_bytes = FontBytes::from(Arc::clone(&raw));
    assert_eq!(font_bytes.as_ref().as_ptr(), raw.as_ptr());
    assert!(format!("{font_bytes:?}").contains(&raw.len().to_string()));

    let mut font_set = FontSet::new();
    let added = font_set.register(font_bytes).unwrap();
    let blob_id = added[0].blob_id;

    assert!(
        Arc::strong_count(&raw) > 1,
        "FontSet must retain shared Arc without copying"
    );
    assert_eq!(font_set.blob_bytes(blob_id).unwrap().as_ptr(), raw.as_ptr());

    // Share across threads safely as Arc<FontSet>.
    let shared_set = Arc::new(font_set);
    let worker_set = Arc::clone(&shared_set);
    let handle = thread::spawn(move || {
        assert_eq!(worker_set.blob_count(), 1);
        assert!(worker_set.has_family("Instrument Sans"));
    });
    handle.join().unwrap();

    drop(shared_set);
    assert_eq!(Arc::strong_count(&raw), 1);

    // Also verify Vec<u8> registration and manual Debug output.
    let mut vec_set = FontSet::new();
    vec_set
        .register(DEFAULT_LATIN_FONTS[2].bytes.to_vec())
        .unwrap();
    let debug_str = format!("{vec_set:?}");
    assert!(debug_str.contains("JetBrains Mono"));
}

#[test]
fn scenario_6_deterministic_registration_including_ttc_and_canonical_casing() {
    let ttc = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, DEFAULT_LATIN_FONTS[2].bytes]);
    let uppercased_italic = replace_ascii_in_name_table(
        DEFAULT_LATIN_FONTS[1].bytes,
        "Instrument Sans",
        "INSTRUMENT SANS",
    );
    // Confirm the patched fixture genuinely carries uppercase family metadata on its own.
    let mut probe_set = FontSet::new();
    let probe_faces = probe_set.register(uppercased_italic.clone()).unwrap();
    assert_eq!(probe_faces.len(), 1);
    assert_eq!(probe_faces[0].family, "INSTRUMENT SANS");
    let probe_families: Vec<&str> = probe_set.family_names().collect();
    assert_eq!(probe_families, vec!["INSTRUMENT SANS"]);

    let mut set_a = FontSet::new();
    let mut set_b = FontSet::new();

    for set in [&mut set_a, &mut set_b] {
        let ttc_faces = set.register(ttc.clone()).unwrap();
        assert_eq!(ttc_faces.len(), 2);
        assert_eq!(ttc_faces[0].face_index, 0);
        assert_eq!(ttc_faces[1].face_index, 1);
        assert_eq!(ttc_faces[0].family, "Instrument Sans");
        assert_eq!(ttc_faces[1].family, "JetBrains Mono");

        let extra_faces = set.register(uppercased_italic.clone()).unwrap();
        assert_eq!(extra_faces.len(), 1);
        // Preserves first-registered canonical display casing in FontFaceInfo.family.
        assert_eq!(extra_faces[0].family, "Instrument Sans");
    }

    assert_eq!(set_a.blob_count(), 2);
    assert_eq!(set_b.blob_count(), 2);
    assert_eq!(set_a.face_count(), 3);
    assert_eq!(set_b.face_count(), 3);
    assert_eq!(set_a.faces(), set_b.faces());

    let expected_ids: Vec<(u32, u32, u32)> = set_a
        .faces()
        .iter()
        .map(|f| (f.id.as_u32(), f.blob_id.as_u32(), f.face_index))
        .collect();
    assert_eq!(expected_ids, vec![(0, 0, 0), (1, 0, 1), (2, 1, 0)]);

    let families_a: Vec<&str> = set_a.family_names().collect();
    let families_b: Vec<&str> = set_b.family_names().collect();
    assert_eq!(families_a, vec!["Instrument Sans", "JetBrains Mono"]);
    assert_eq!(families_a, families_b);

    assert_eq!(
        set_a.family_faces("Instrument Sans"),
        set_b.family_faces("Instrument Sans")
    );
    assert_eq!(
        set_a.family_faces("JetBrains Mono"),
        set_b.family_faces("JetBrains Mono")
    );
}

#[test]
fn scenario_7_fail_fast_atomic_rejection_of_invalid_and_corrupt_fvar_fonts() {
    let mut font_set = FontSet::new();
    font_set.register(DEFAULT_LATIN_FONTS[0].bytes).unwrap();

    let snapshot_blob_count = font_set.blob_count();
    let snapshot_face_count = font_set.face_count();
    let snapshot_faces: Vec<FontFaceInfo> = font_set.faces().to_vec();
    let snapshot_families: Vec<String> = font_set.family_names().map(str::to_owned).collect();

    let assert_unchanged = |set: &FontSet| {
        assert_eq!(set.blob_count(), snapshot_blob_count);
        assert_eq!(set.face_count(), snapshot_face_count);
        assert_eq!(set.faces(), snapshot_faces.as_slice());
        let families: Vec<String> = set.family_names().map(str::to_owned).collect();
        assert_eq!(families, snapshot_families);
    };

    // 1. Empty bytes.
    let err = font_set.register(&[][..]).unwrap_err();
    assert_eq!(err.code(), ErrorCode::EmptyFontData);
    assert!(matches!(err, F10Error::EmptyFontData));
    assert_unchanged(&font_set);

    // 2. Random / garbage bytes.
    let err = font_set
        .register(b"definitely not an OpenType font".to_vec())
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidFont);
    assert!(matches!(err, F10Error::InvalidFont { .. }));
    assert_unchanged(&font_set);

    // 3. Truncated valid font.
    let err = font_set
        .register(DEFAULT_LATIN_FONTS[1].bytes[..64].to_vec())
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidFont);
    assert!(matches!(err, F10Error::InvalidFont { .. }));
    assert_unchanged(&font_set);

    // 4. Truncated and zero-face TTC headers.
    let err = font_set.register(b"ttcf\x00\x01".to_vec()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidFont);
    assert_unchanged(&font_set);

    let err = font_set
        .register(b"ttcf\x00\x01\x00\x00\x00\x00\x00\x00".to_vec())
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidFont);
    assert_unchanged(&font_set);

    // 5. Partial / corrupt 2-face `.ttc` (face 0 valid, face 1 corrupt).
    let mut partial_ttc = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, DEFAULT_LATIN_FONTS[2].bytes]);
    let face1_offset =
        usize::try_from(u32::from_be_bytes(partial_ttc[16..20].try_into().unwrap())).unwrap();
    partial_ttc[face1_offset..face1_offset + 12].fill(0xFF);
    let err = font_set.register(partial_ttc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidFont);
    assert!(matches!(err, F10Error::InvalidFont { .. }));
    assert_unchanged(&font_set);

    // 6. Corrupt `fvar` header variants: truncated header, unsupported version, bad axisSize,
    //    truncated axis array (axisCount=1 with 0 bytes of axis records), out-of-bounds offset.
    let base = DEFAULT_LATIN_FONTS[2].bytes;
    let truncated_fvar_header = inject_raw_fvar(base, vec![0x00, 0x01, 0x00, 0x00, 0x00, 0x10]);

    let mut bad_version_fvar = build_fvar_table(&[(*b"wght", 100.0, 400.0, 900.0)]);
    bad_version_fvar[0..2].copy_from_slice(&2_u16.to_be_bytes());
    let bad_version_font = inject_raw_fvar(base, bad_version_fvar);

    let mut bad_axis_size_fvar = build_fvar_table(&[(*b"wght", 100.0, 400.0, 900.0)]);
    bad_axis_size_fvar[10..12].copy_from_slice(&16_u16.to_be_bytes());
    let bad_axis_size_font = inject_raw_fvar(base, bad_axis_size_fvar);

    let mut bad_zero_axis_size_fvar = build_fvar_table(&[]);
    bad_zero_axis_size_fvar[10..12].copy_from_slice(&0_u16.to_be_bytes());
    let bad_zero_axis_size_font = inject_raw_fvar(base, bad_zero_axis_size_fvar);

    let mut bad_zero_axis_offset_fvar = build_fvar_table(&[]);
    bad_zero_axis_offset_fvar[4..6].copy_from_slice(&0_u16.to_be_bytes());
    let bad_zero_axis_offset_font = inject_raw_fvar(base, bad_zero_axis_offset_fvar);

    let mut truncated_axes_fvar = build_fvar_table(&[(*b"wght", 100.0, 400.0, 900.0)]);
    truncated_axes_fvar.truncate(16); // header claims axisCount=1, body missing
    let truncated_axes_font = inject_raw_fvar(base, truncated_axes_fvar);

    // Invalid axis bounds: min > max, default < min, default > max.
    let min_gt_max = inject_raw_fvar(base, build_fvar_table(&[(*b"wght", 900.0, 500.0, 100.0)]));
    let default_lt_min =
        inject_raw_fvar(base, build_fvar_table(&[(*b"wght", 300.0, 200.0, 900.0)]));
    let default_gt_max =
        inject_raw_fvar(base, build_fvar_table(&[(*b"wght", 100.0, 950.0, 900.0)]));

    // Duplicate axis tags.
    let duplicate_tags = inject_raw_fvar(
        base,
        build_fvar_table(&[
            (*b"wght", 100.0, 400.0, 900.0),
            (*b"wght", 200.0, 400.0, 800.0),
        ]),
    );

    // Non-ASCII and control-char axis tags.
    let non_ascii_tag = inject_raw_fvar(
        base,
        build_fvar_table(&[([0x80, b'g', b'h', b't'], 100.0, 400.0, 900.0)]),
    );
    let control_char_tag = inject_raw_fvar(
        base,
        build_fvar_table(&[([0x00, b'g', b'h', b't'], 100.0, 400.0, 900.0)]),
    );

    // Corrupt `fvar` table record pointing past EOF.
    let mut oob_fvar_font = inject_fvar_wght(base);
    let num_tables = usize::from(read_be_u16(&oob_fvar_font, 4));
    for idx in 0..num_tables {
        let rec = 12 + idx * 16;
        if &oob_fvar_font[rec..rec + 4] == b"fvar" {
            let bad_offset = to_u32(oob_fvar_font.len() + 64);
            oob_fvar_font[rec + 8..rec + 12].copy_from_slice(&bad_offset.to_be_bytes());
            break;
        }
    }

    // 2-face `.ttc` where face 0 is valid static and face 1 has corrupt `fvar`.
    let static_face0 = strip_to_static_ttf(DEFAULT_LATIN_FONTS[0].bytes);
    let corrupt_mixed_ttc = pack_ttc(&[&static_face0, &duplicate_tags]);

    let invalid_cases: [(&str, Vec<u8>); 14] = [
        ("truncated fvar header", truncated_fvar_header),
        ("unsupported fvar version", bad_version_font),
        ("invalid fvar axisSize", bad_axis_size_font),
        (
            "invalid fvar axisSize with axisCount=0",
            bad_zero_axis_size_font,
        ),
        (
            "invalid fvar axesArrayOffset with axisCount=0",
            bad_zero_axis_offset_font,
        ),
        ("truncated fvar axes array", truncated_axes_font),
        ("min > max", min_gt_max),
        ("default < min", default_lt_min),
        ("default > max", default_gt_max),
        ("duplicate axis tags", duplicate_tags),
        ("non-ASCII axis tag", non_ascii_tag),
        ("control-char axis tag", control_char_tag),
        ("out-of-bounds fvar record", oob_fvar_font),
        ("mixed ttc with corrupt fvar face", corrupt_mixed_ttc),
    ];

    for (label, bytes) in invalid_cases {
        let err = font_set
            .register(bytes)
            .expect_err(&format!("expected InvalidFont for {label}"));
        assert_eq!(err.code(), ErrorCode::InvalidFont, "case: {label}");
        assert!(
            matches!(err, F10Error::InvalidFont { .. }),
            "case: {label}, got {err:?}"
        );
        assert_unchanged(&font_set);
    }
}

#[test]
fn scenario_8_variable_font_registration_axes_metadata_and_mixed_ttc() {
    let static_sans = strip_to_static_ttf(DEFAULT_LATIN_FONTS[0].bytes);
    let variable_wght = inject_fvar_wght(DEFAULT_LATIN_FONTS[2].bytes);
    let multi_axis = inject_raw_fvar(
        DEFAULT_LATIN_FONTS[0].bytes,
        build_fvar_table(&[
            (*b"opsz", 8.0, 14.0, 72.0),
            (*b"wght", 100.0, 400.0, 900.0),
            (*b"slnt", -10.0, 0.0, 0.0),
        ]),
    );
    let zero_axis = inject_raw_fvar(DEFAULT_LATIN_FONTS[2].bytes, build_fvar_table(&[]));

    // Stripped static `.ttf`: registers cleanly with empty `axes` and omits `axes` from JSON.
    let mut static_set = FontSet::new();
    let static_added = static_set.register(static_sans.clone()).unwrap();
    assert_eq!(static_added.len(), 1);
    assert_eq!(static_added[0].family, "Instrument Sans");
    assert!(static_added[0].axes.is_empty());
    let static_json = serde_json::to_value(static_added).unwrap();
    assert!(static_json[0].get("axes").is_none());

    // Single variable `.ttf`: registers atomically and reports `axes`.
    let mut single_set = FontSet::new();
    let added = single_set.register(variable_wght.clone()).unwrap();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].family, "JetBrains Mono");
    assert_eq!(added[0].weight, 400);
    assert_eq!(added[0].slant, FontSlant::Normal);
    assert_eq!(
        added[0].axes,
        vec![FontAxisInfo {
            tag: "wght".to_owned(),
            min: 100.0,
            default: 400.0,
            max: 900.0,
        }]
    );
    let single_json = serde_json::to_value(added).unwrap();
    assert_eq!(
        single_json[0]["axes"],
        serde_json::json!([{ "tag": "wght", "min": 100.0, "default": 400.0, "max": 900.0 }])
    );

    // Multi-axis variable `.ttf` preserves `fvar` index order (not re-sorted alphabetically).
    let added_multi = single_set.register(multi_axis).unwrap();
    assert_eq!(added_multi.len(), 1);
    assert_eq!(
        added_multi[0].axes,
        vec![
            FontAxisInfo {
                tag: "opsz".to_owned(),
                min: 8.0,
                default: 14.0,
                max: 72.0,
            },
            FontAxisInfo {
                tag: "wght".to_owned(),
                min: 100.0,
                default: 400.0,
                max: 900.0,
            },
            FontAxisInfo {
                tag: "slnt".to_owned(),
                min: -10.0,
                default: 0.0,
                max: 0.0,
            },
        ]
    );

    // Valid `fvar` with `axis_count == 0` is treated as non-variable (`axes: []`, omitted in JSON).
    let added_zero = single_set.register(zero_axis).unwrap();
    assert_eq!(added_zero.len(), 1);
    assert!(added_zero[0].axes.is_empty());
    let zero_json = serde_json::to_value(added_zero).unwrap();
    assert!(zero_json[0].get("axes").is_none());

    // 2-face `.ttc` mixing static face 0 + variable face 1 registers atomically.
    let mixed_ttc = pack_ttc(&[&static_sans, &variable_wght]);
    let mut ttc_set = FontSet::new();
    let ttc_faces = ttc_set.register(mixed_ttc).unwrap();
    assert_eq!(ttc_faces.len(), 2);
    assert_eq!(ttc_faces[0].face_index, 0);
    assert_eq!(ttc_faces[0].family, "Instrument Sans");
    assert!(ttc_faces[0].axes.is_empty());
    assert_eq!(ttc_faces[1].face_index, 1);
    assert_eq!(ttc_faces[1].family, "JetBrains Mono");
    assert_eq!(
        ttc_faces[1].axes,
        vec![FontAxisInfo {
            tag: "wght".to_owned(),
            min: 100.0,
            default: 400.0,
            max: 900.0,
        }]
    );

    // Static face omits `axes` from serialized JSON; variable face includes `axes`.
    let ttc_json = serde_json::to_value(ttc_faces).unwrap();
    assert!(ttc_json[0].get("axes").is_none());
    assert_eq!(
        ttc_json[1]["axes"],
        serde_json::json!([{ "tag": "wght", "min": 100.0, "default": 400.0, "max": 900.0 }])
    );
}
