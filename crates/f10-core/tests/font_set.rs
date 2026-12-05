//! Public contract integration tests for `f10_core::FontSet` (Scenarios 3–7).

use std::sync::Arc;
use std::thread;

use f10_core::{ErrorCode, F10Error, FontBytes, FontFaceInfo, FontSet, FontSlant};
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

/// Rebuilds an SFNT font buffer with an additional OpenType `fvar` table declaring a `wght` axis.
fn inject_fvar_wght(font_bytes: &[u8]) -> Vec<u8> {
    let sfnt_version = read_tag(font_bytes, 0);
    let num_tables = usize::from(read_be_u16(font_bytes, 4));

    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(num_tables + 1);
    for idx in 0..num_tables {
        let rec = 12 + idx * 16;
        let tag = read_tag(font_bytes, rec);
        let offset = to_usize(read_be_u32(font_bytes, rec + 8));
        let length = to_usize(read_be_u32(font_bytes, rec + 12));
        tables.push((tag, font_bytes[offset..offset + length].to_vec()));
    }

    // OpenType `fvar` v1.0 header (16 bytes) + 1 `VariationAxisRecord` (20 bytes).
    let mut fvar = Vec::with_capacity(36);
    fvar.extend_from_slice(&1_u16.to_be_bytes()); // majorVersion
    fvar.extend_from_slice(&0_u16.to_be_bytes()); // minorVersion
    fvar.extend_from_slice(&16_u16.to_be_bytes()); // axesArrayOffset
    fvar.extend_from_slice(&2_u16.to_be_bytes()); // reserved
    fvar.extend_from_slice(&1_u16.to_be_bytes()); // axisCount
    fvar.extend_from_slice(&20_u16.to_be_bytes()); // axisSize
    fvar.extend_from_slice(&0_u16.to_be_bytes()); // instanceCount
    fvar.extend_from_slice(&8_u16.to_be_bytes()); // instanceSize
    fvar.extend_from_slice(b"wght"); // axisTag
    fvar.extend_from_slice(&(100_u32 << 16).to_be_bytes()); // minValue (Fixed 16.16)
    fvar.extend_from_slice(&(400_u32 << 16).to_be_bytes()); // defaultValue (Fixed 16.16)
    fvar.extend_from_slice(&(900_u32 << 16).to_be_bytes()); // maxValue (Fixed 16.16)
    fvar.extend_from_slice(&0_u16.to_be_bytes()); // flags
    fvar.extend_from_slice(&256_u16.to_be_bytes()); // axisNameID

    tables.push((*b"fvar", fvar));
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

    for (idx, (tag, data)) in tables.iter().enumerate() {
        while !out.len().is_multiple_of(4) {
            out.push(0);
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

    out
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

    assert_eq!(font_set.blob_count(), 12);
    assert_eq!(font_set.face_count(), 12);

    let families: Vec<&str> = font_set.family_names().collect();
    assert_eq!(
        families,
        vec!["Instrument Sans", "IBM Plex Mono", "Newsreader 16pt"]
    );

    assert!(font_set.has_family("Instrument Sans"));
    assert!(font_set.has_family("instrument sans"));
    assert!(font_set.has_family("INSTRUMENT SANS"));
    assert!(font_set.has_family("IBM Plex Mono"));
    assert!(font_set.has_family("ibm plex mono"));
    assert!(font_set.has_family("Newsreader 16pt"));
    assert!(font_set.has_family("newsreader 16pt"));
    assert!(!font_set.has_family("Nonexistent Family"));

    let instrument_ids = font_set.family_faces("instrument sans").unwrap();
    assert_eq!(instrument_ids.len(), 6);
    let instrument_styles: Vec<(u16, FontSlant)> = instrument_ids
        .iter()
        .map(|id| {
            let info = font_set.face(*id).unwrap();
            assert_eq!(info.family, "Instrument Sans");
            assert_eq!(info.face_index, 0);
            (info.weight, info.slant)
        })
        .collect();
    assert_eq!(
        instrument_styles,
        vec![
            (400, FontSlant::Normal),
            (400, FontSlant::Italic),
            (500, FontSlant::Normal),
            (600, FontSlant::Normal),
            (700, FontSlant::Normal),
            (700, FontSlant::Italic),
        ]
    );

    let plex_ids = font_set.family_faces("IBM PLEX MONO").unwrap();
    assert_eq!(plex_ids.len(), 2);
    let plex_styles: Vec<(u16, FontSlant)> = plex_ids
        .iter()
        .map(|id| {
            let info = font_set.face(*id).unwrap();
            assert_eq!(info.family, "IBM Plex Mono");
            assert_eq!(info.face_index, 0);
            (info.weight, info.slant)
        })
        .collect();
    assert_eq!(
        plex_styles,
        vec![(400, FontSlant::Normal), (700, FontSlant::Normal)]
    );

    let newsreader_ids = font_set.family_faces("NEWSREADER 16PT").unwrap();
    assert_eq!(newsreader_ids.len(), 4);
    let newsreader_styles: Vec<(u16, FontSlant)> = newsreader_ids
        .iter()
        .map(|id| {
            let info = font_set.face(*id).unwrap();
            assert_eq!(info.family, "Newsreader 16pt");
            assert_eq!(info.face_index, 0);
            (info.weight, info.slant)
        })
        .collect();
    assert_eq!(
        newsreader_styles,
        vec![
            (400, FontSlant::Normal),
            (400, FontSlant::Italic),
            (700, FontSlant::Normal),
            (700, FontSlant::Italic),
        ]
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
        .register(DEFAULT_LATIN_FONTS[6].bytes.to_vec())
        .unwrap();
    let debug_str = format!("{vec_set:?}");
    assert!(debug_str.contains("IBM Plex Mono"));
}

#[test]
fn scenario_6_deterministic_registration_including_ttc_and_canonical_casing() {
    let ttc = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, DEFAULT_LATIN_FONTS[6].bytes]);
    let uppercased_bold = replace_ascii_in_name_table(
        DEFAULT_LATIN_FONTS[4].bytes,
        "Instrument Sans",
        "INSTRUMENT SANS",
    );
    // Confirm the patched fixture genuinely carries uppercase family metadata on its own.
    let mut probe_set = FontSet::new();
    let probe_faces = probe_set.register(uppercased_bold.clone()).unwrap();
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
        assert_eq!(ttc_faces[1].family, "IBM Plex Mono");

        let extra_faces = set.register(uppercased_bold.clone()).unwrap();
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
    assert_eq!(families_a, vec!["Instrument Sans", "IBM Plex Mono"]);
    assert_eq!(families_a, families_b);

    assert_eq!(
        set_a.family_faces("Instrument Sans"),
        set_b.family_faces("Instrument Sans")
    );
    assert_eq!(
        set_a.family_faces("IBM Plex Mono"),
        set_b.family_faces("IBM Plex Mono")
    );
}

#[test]
fn scenario_7_fail_fast_atomic_rejection_of_invalid_and_variable_fonts() {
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
    let mut partial_ttc = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, DEFAULT_LATIN_FONTS[6].bytes]);
    let face1_offset =
        usize::try_from(u32::from_be_bytes(partial_ttc[16..20].try_into().unwrap())).unwrap();
    partial_ttc[face1_offset..face1_offset + 12].fill(0xFF);
    let err = font_set.register(partial_ttc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidFont);
    assert!(matches!(err, F10Error::InvalidFont { .. }));
    assert_unchanged(&font_set);

    // 6. Static font patched with a valid OpenType `fvar` table (`wght` axis).
    let variable_font = inject_fvar_wght(DEFAULT_LATIN_FONTS[6].bytes);
    let err = font_set.register(variable_font.clone()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnsupportedVariableFont);
    let F10Error::UnsupportedVariableFont {
        family,
        face_index,
        axes,
    } = err
    else {
        panic!("expected UnsupportedVariableFont, got {err:?}");
    };
    assert_eq!(family, "IBM Plex Mono");
    assert_eq!(face_index, 0);
    assert_eq!(axes, vec!["wght".to_owned()]);
    assert_unchanged(&font_set);

    // 7. 2-face `.ttc` where face 0 is static and face 1 has `fvar` (`wght` axis).
    let mixed_ttc = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, &variable_font]);
    let err = font_set.register(mixed_ttc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnsupportedVariableFont);
    let F10Error::UnsupportedVariableFont {
        family,
        face_index,
        axes,
    } = err
    else {
        panic!("expected UnsupportedVariableFont on face 1, got {err:?}");
    };
    assert_eq!(family, "IBM Plex Mono");
    assert_eq!(face_index, 1);
    assert_eq!(axes, vec!["wght".to_owned()]);
    assert_unchanged(&font_set);
}
