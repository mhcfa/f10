//! Hermetic shaping, `cap_height_pt`, and `FontMeasurer` unit tests (Scenarios 1–8).

use f10_fonts::DEFAULT_LATIN_FONTS;

use crate::fonts::{FontSet, FontVariationCoord};
use crate::geometry::{Point, Pt};
use crate::id::FontBlobId;
use crate::spec::TextAlign;
use crate::test_support::font_fixtures::{
    VariableAxisSpec, VariableTtfSpec, build_variable_cff2_otf, build_variable_ttf,
    strip_variation_tables,
};
use crate::text::{
    CAP_HEIGHT_FALLBACK_RATIO, ContentWidths, FontMeasurer, MAX_INLINE_MISSING_GLYPHS,
    MissingGlyph, ParagraphSpec, SUPERSCRIPT_BASELINE_SHIFT_RATIO, SUPERSCRIPT_SIZE_SCALE,
    ShapedParagraph, ShapingRun, ShapingRunStyle, TextMeasureStyle, TextShaper,
    TextWidthConstraint, WrappedLine, WrappedText, cap_height_pt, extract_span_rects,
    format_missing_glyphs_message,
};

fn pt(value: f32) -> Pt {
    Pt::new("test", value).unwrap()
}

fn default_latin_font_set() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    fonts
}

fn sans_run_style<'a>(families: &'a [&'a str], size: f32) -> ShapingRunStyle<'a> {
    ShapingRunStyle {
        families,
        size: pt(size),
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
        superscript: false,
    }
}

fn measure_style<'a>(families: &'a [&'a str], size: f32) -> TextMeasureStyle<'a> {
    TextMeasureStyle {
        families,
        size: pt(size),
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    }
}

fn single_run_spec<'a>(
    text: &'a str,
    style: ShapingRunStyle<'a>,
    leading: f32,
    align: TextAlign,
) -> ([ShapingRun<'a>; 1], ShapingRunStyle<'a>, Pt, TextAlign) {
    let runs = [ShapingRun {
        text,
        style,
        run_index: 0,
        link_index: None,
    }];
    (runs, style, pt(leading), align)
}

// ---------------------------------------------------------------------------
// Hermetic SFNT / TTC test fixture builders
// ---------------------------------------------------------------------------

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

type SfntTable = ([u8; 4], Vec<u8>);

fn read_sfnt_tables(font_bytes: &[u8]) -> ([u8; 4], Vec<SfntTable>) {
    let sfnt_version: [u8; 4] = font_bytes[0..4].try_into().unwrap();
    let num_tables = usize::from(u16::from_be_bytes([font_bytes[4], font_bytes[5]]));
    let mut tables = Vec::with_capacity(num_tables);
    for idx in 0..num_tables {
        let rec = 12 + idx * 16;
        let tag: [u8; 4] = font_bytes[rec..rec + 4].try_into().unwrap();
        let offset = usize::try_from(u32::from_be_bytes(
            font_bytes[rec + 8..rec + 12].try_into().unwrap(),
        ))
        .unwrap();
        let length = usize::try_from(u32::from_be_bytes(
            font_bytes[rec + 12..rec + 16].try_into().unwrap(),
        ))
        .unwrap();
        tables.push((tag, font_bytes[offset..offset + length].to_vec()));
    }
    (sfnt_version, tables)
}

fn build_sfnt(sfnt_version: [u8; 4], mut tables: Vec<SfntTable>) -> Vec<u8> {
    tables.sort_by_key(|(tag, _)| *tag);

    let num_tables = u16::try_from(tables.len()).unwrap();
    let entry_selector = u16::try_from(num_tables.ilog2()).unwrap();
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
        let offset = u32::try_from(out.len()).unwrap();
        let length = u32::try_from(data.len()).unwrap();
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

fn pack_ttc(faces: &[&[u8]]) -> Vec<u8> {
    let num_fonts = u32::try_from(faces.len()).unwrap();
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
        let face_offset = u32::try_from(out.len()).unwrap();
        let offset_slot = 12 + index * 4;
        out[offset_slot..offset_slot + 4].copy_from_slice(&face_offset.to_be_bytes());

        let start = out.len();
        out.extend_from_slice(face);

        let num_tables = usize::from(u16::from_be_bytes([face[4], face[5]]));
        for table_idx in 0..num_tables {
            let rec_offset = start + 12 + table_idx * 16;
            let orig = u32::from_be_bytes(out[rec_offset + 8..rec_offset + 12].try_into().unwrap());
            let patched = orig.checked_add(face_offset).unwrap();
            out[rec_offset + 8..rec_offset + 12].copy_from_slice(&patched.to_be_bytes());
        }
    }
    out
}

fn build_utf16_name_table(family: &str, subfamily: &str, postscript: &str) -> Vec<u8> {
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
        let offset = u16::try_from(string_storage.len()).unwrap();
        let encoded: Vec<u8> = value.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let length = u16::try_from(encoded.len()).unwrap();
        string_storage.extend_from_slice(&encoded);
        records.push((name_id, length, offset));
    }

    let count = u16::try_from(records.len()).unwrap();
    let storage_offset = u16::try_from(6 + records.len() * 12).unwrap();

    let mut out = Vec::with_capacity(usize::from(storage_offset) + string_storage.len());
    out.extend_from_slice(&0_u16.to_be_bytes()); // format 0
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&storage_offset.to_be_bytes());
    for (name_id, length, offset) in records {
        out.extend_from_slice(&3_u16.to_be_bytes()); // platformID: Windows
        out.extend_from_slice(&1_u16.to_be_bytes()); // encodingID: Unicode BMP
        out.extend_from_slice(&0x0409_u16.to_be_bytes()); // languageID: en-US
        out.extend_from_slice(&name_id.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(&offset.to_be_bytes());
    }
    out.extend_from_slice(&string_storage);
    out
}

/// Builds a minimal OpenType `cmap` table with a single format-4 subtable mapping exact
/// sorted BMP `(codepoint, glyph_id)` single-codepoint segments.
fn build_format4_cmap(mappings: &[(u16, u16)]) -> Vec<u8> {
    let mut segments: Vec<(u16, u16)> = mappings.to_vec();
    segments.sort_by_key(|(cp, _)| *cp);
    segments.push((0xFFFF, 0));

    let seg_count = u16::try_from(segments.len()).unwrap();
    let seg_count_x2 = seg_count * 2;
    let entry_selector = u16::try_from(seg_count.ilog2()).unwrap();
    let search_range = (1_u16 << entry_selector) * 2;
    let range_shift = seg_count_x2 - search_range;

    let mut subtable = Vec::new();
    subtable.extend_from_slice(&4_u16.to_be_bytes()); // format 4
    subtable.extend_from_slice(&0_u16.to_be_bytes()); // length placeholder
    subtable.extend_from_slice(&0_u16.to_be_bytes()); // language
    subtable.extend_from_slice(&seg_count_x2.to_be_bytes());
    subtable.extend_from_slice(&search_range.to_be_bytes());
    subtable.extend_from_slice(&entry_selector.to_be_bytes());
    subtable.extend_from_slice(&range_shift.to_be_bytes());

    // endCode[]
    for (cp, _) in &segments {
        subtable.extend_from_slice(&cp.to_be_bytes());
    }
    subtable.extend_from_slice(&0_u16.to_be_bytes()); // reservedPad
    // startCode[]
    for (cp, _) in &segments {
        subtable.extend_from_slice(&cp.to_be_bytes());
    }
    // idDelta[]
    for &(cp, gid) in &segments {
        let delta = if cp == 0xFFFF {
            1_u16
        } else {
            gid.wrapping_sub(cp)
        };
        subtable.extend_from_slice(&delta.to_be_bytes());
    }
    // idRangeOffset[] (all 0)
    for _ in &segments {
        subtable.extend_from_slice(&0_u16.to_be_bytes());
    }

    let subtable_len = u16::try_from(subtable.len()).unwrap();
    subtable[2..4].copy_from_slice(&subtable_len.to_be_bytes());

    let mut cmap = Vec::with_capacity(12 + subtable.len());
    cmap.extend_from_slice(&0_u16.to_be_bytes()); // version
    cmap.extend_from_slice(&1_u16.to_be_bytes()); // numTables
    cmap.extend_from_slice(&3_u16.to_be_bytes()); // platformID: Windows
    cmap.extend_from_slice(&1_u16.to_be_bytes()); // encodingID: Unicode BMP
    cmap.extend_from_slice(&12_u32.to_be_bytes()); // subtable offset
    cmap.extend_from_slice(&subtable);
    cmap
}

fn build_synthetic_cjk_font() -> Vec<u8> {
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

fn build_synthetic_arabic_font() -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[2].bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Test Arabic", "Regular", "TestArabic-Regular"),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[
            (0x0020, 3), // space
            (0x0627, 4), // ا (Alef, strong RTL)
            (0x0628, 5), // ب (Beh, strong RTL)
            (0x062A, 6), // ت (Teh, strong RTL)
        ]),
    ));
    build_sfnt(version, tables)
}

fn patch_font_without_os2(font_bytes: &[u8], family: &str) -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(font_bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"OS/2" && tag != b"name");
    tables.push((
        *b"name",
        build_utf16_name_table(family, "Regular", "NoOS2-Regular"),
    ));
    build_sfnt(version, tables)
}

fn patch_font_os2_v1(font_bytes: &[u8], family: &str) -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(font_bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name");
    for (tag, data) in &mut tables {
        if tag == b"OS/2" {
            data[0..2].copy_from_slice(&1_u16.to_be_bytes());
            data.truncate(86);
        }
    }
    tables.push((
        *b"name",
        build_utf16_name_table(family, "Regular", "OS2V1-Regular"),
    ));
    build_sfnt(version, tables)
}

fn patch_font_os2_zero_cap_height(font_bytes: &[u8], family: &str) -> Vec<u8> {
    let (version, mut tables) = read_sfnt_tables(font_bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name");
    for (tag, data) in &mut tables {
        if tag == b"OS/2" {
            data[88..90].copy_from_slice(&0_i16.to_be_bytes());
        }
    }
    tables.push((
        *b"name",
        build_utf16_name_table(family, "Regular", "ZeroCap-Regular"),
    ));
    build_sfnt(version, tables)
}

// ---------------------------------------------------------------------------
// Scenario 1: Hermetic shaping & bit-for-bit determinism
// ---------------------------------------------------------------------------

#[test]
fn scenario_1_hermetic_shaping_and_bit_for_bit_determinism() {
    let fonts = default_latin_font_set();
    let reused = TextShaper::new(&fonts);
    let fresh = TextShaper::new(&fonts);

    let families = ["Instrument Sans"];
    let style = sans_run_style(&families, 11.0);
    let (runs, base_style, leading, align) =
        single_run_spec("Quarterly Revenue +12.4%", style, 15.0, TextAlign::Start);
    let spec = ParagraphSpec {
        base_style,
        leading,
        align,
        runs: &runs,
    };

    let first = reused.shape_paragraph(&spec, TextWidthConstraint::Tight(pt(120.0)));
    assert!(!first.lines.is_empty());
    assert!(first.width.is_positive());
    assert!(first.missing_glyphs.is_empty());

    // Interleave a different style/width on the reused shaper to verify zero stale scratch state.
    let mono_families = ["JetBrains Mono"];
    let mono_style = sans_run_style(&mono_families, 8.0);
    let (mono_runs, mono_base, mono_leading, mono_align) =
        single_run_spec("0123456789\nABC", mono_style, 10.0, TextAlign::Center);
    let _ = reused.shape_paragraph(
        &ParagraphSpec {
            base_style: mono_base,
            leading: mono_leading,
            align: mono_align,
            runs: &mono_runs,
        },
        TextWidthConstraint::Tight(pt(40.0)),
    );

    let second = reused.shape_paragraph(&spec, TextWidthConstraint::Tight(pt(120.0)));
    let from_fresh = fresh.shape_paragraph(&spec, TextWidthConstraint::Tight(pt(120.0)));
    assert_eq!(first, second);
    assert_eq!(first, from_fresh);

    // Empty FontSet must never resolve OS fonts or emit fallback glyphs.
    let empty_fonts = FontSet::new();
    let empty_shaper = TextShaper::new(&empty_fonts);
    assert!(format!("{empty_shaper:?}").contains("font_faces: 0"));

    for os_family in ["Arial", "Helvetica", "DejaVu Sans"] {
        let os_families = [os_family];
        let os_style = sans_run_style(&os_families, 10.0);
        let (os_runs, os_base, os_leading, os_align) =
            single_run_spec("Hello", os_style, 14.0, TextAlign::Start);
        let os_spec = ParagraphSpec {
            base_style: os_base,
            leading: os_leading,
            align: os_align,
            runs: &os_runs,
        };

        let widths = empty_shaper.measure_content_widths(&os_spec);
        assert_eq!(
            widths,
            ContentWidths {
                min: Pt::ZERO,
                max: Pt::ZERO
            }
        );

        let shaped = empty_shaper.shape_paragraph(&os_spec, TextWidthConstraint::Unbounded);
        assert_eq!(shaped.width, Pt::ZERO);
        let total_glyph_runs: usize = shaped.lines.iter().map(|line| line.glyph_runs.len()).sum();
        assert_eq!(total_glyph_runs, 0, "expected zero faces for {os_family}");
        assert_eq!(shaped.missing_glyphs.len(), 5);

        let measured = empty_shaper.measure_text("Hello", &measure_style(&os_families, 10.0));
        assert_eq!(measured.width, Pt::ZERO);
        assert_eq!(measured.cap_height, pt(7.0));
        assert_eq!(measured.missing_glyphs.len(), 5);
    }
}

// ---------------------------------------------------------------------------
// Scenario 2: Tabular numeral ('tnum' 1) exact digit parity
// ---------------------------------------------------------------------------

#[test]
fn scenario_2_tabular_numeral_exact_digit_parity() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let families = ["Instrument Sans"];
    let digits = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

    let mut prop_shape_widths = Vec::with_capacity(10);
    let mut prop_meas_widths = Vec::with_capacity(10);
    let mut tnum_shape_widths = Vec::with_capacity(10);
    let mut tnum_meas_widths = Vec::with_capacity(10);

    for digit in digits {
        let mut prop_run_style = sans_run_style(&families, 10.0);
        prop_run_style.tnum = false;
        let (prop_runs, prop_base, prop_leading, prop_align) =
            single_run_spec(digit, prop_run_style, 14.0, TextAlign::Start);
        let prop_shaped = shaper.shape_paragraph(
            &ParagraphSpec {
                base_style: prop_base,
                leading: prop_leading,
                align: prop_align,
                runs: &prop_runs,
            },
            TextWidthConstraint::Unbounded,
        );
        let mut prop_ms = measure_style(&families, 10.0);
        prop_ms.tnum = false;
        let prop_measured = shaper.measure_text(digit, &prop_ms);
        assert_eq!(prop_shaped.width, prop_measured.width);
        prop_shape_widths.push(prop_shaped.width);
        prop_meas_widths.push(prop_measured.width);

        let mut tnum_run_style = sans_run_style(&families, 10.0);
        tnum_run_style.tnum = true;
        let (tnum_runs, tnum_base, tnum_leading, tnum_align) =
            single_run_spec(digit, tnum_run_style, 14.0, TextAlign::Start);
        let tnum_shaped = shaper.shape_paragraph(
            &ParagraphSpec {
                base_style: tnum_base,
                leading: tnum_leading,
                align: tnum_align,
                runs: &tnum_runs,
            },
            TextWidthConstraint::Unbounded,
        );
        let mut tnum_ms = measure_style(&families, 10.0);
        tnum_ms.tnum = true;
        let tnum_measured = shaper.measure_text(digit, &tnum_ms);
        assert_eq!(tnum_shaped.width, tnum_measured.width);
        tnum_shape_widths.push(tnum_shaped.width);
        tnum_meas_widths.push(tnum_measured.width);
    }

    // Proportional digits have unequal widths (`width("1") < width("0")`).
    assert!(prop_shape_widths[1] < prop_shape_widths[0]);
    assert!(prop_meas_widths[1] < prop_meas_widths[0]);

    // Tabular digits have exact 0.0000pt bit-for-bit equality across all 10 digits.
    let expected_tnum_width = tnum_shape_widths[0];
    assert!(expected_tnum_width.is_positive());
    for idx in 0..10 {
        assert_eq!(
            tnum_shape_widths[idx], expected_tnum_width,
            "tnum shape width mismatch for digit {idx}"
        );
        assert_eq!(
            tnum_meas_widths[idx], expected_tnum_width,
            "tnum measure_text width mismatch for digit {idx}"
        );
    }
}

// ---------------------------------------------------------------------------
// Scenario 3: Intrinsic widths, wrapping, alignment, letter_spacing,
//             \u{00A0} / \u{2060}, \n, and empty text
// ---------------------------------------------------------------------------

#[test]
fn scenario_3_intrinsic_widths_wrapping_alignment_spacing_newlines_and_empty() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let families = ["Instrument Sans"];
    let style = sans_run_style(&families, 10.0);

    // Breakable "$100 M" has min < max and wraps under intermediate max_width.
    let (break_runs, break_base, break_leading, break_align) =
        single_run_spec("$100 M", style, 14.0, TextAlign::Start);
    let break_spec = ParagraphSpec {
        base_style: break_base,
        leading: break_leading,
        align: break_align,
        runs: &break_runs,
    };
    let break_widths = shaper.measure_content_widths(&break_spec);
    assert!(break_widths.min.is_positive());
    assert!(break_widths.min < break_widths.max);
    let mid_width = pt((break_widths.min.get() + break_widths.max.get()) * 0.5);
    let wrapped = shaper.shape_paragraph(&break_spec, TextWidthConstraint::Tight(mid_width));
    assert_eq!(wrapped.lines.len(), 2);
    assert_eq!(wrapped.height, pt(28.0));

    // Non-breaking "$100\u{00A0}M" and word-joined "foo\u{2060}bar" have min == max and stay unbroken.
    for indivisible in ["$100\u{00A0}M", "foo\u{2060}bar"] {
        let (runs, base_style, leading, align) =
            single_run_spec(indivisible, style, 14.0, TextAlign::Start);
        let spec = ParagraphSpec {
            base_style,
            leading,
            align,
            runs: &runs,
        };
        let cw = shaper.measure_content_widths(&spec);
        assert_eq!(cw.min, cw.max, "expected min == max for {indivisible:?}");
        assert!(cw.max.is_positive());

        let narrow =
            shaper.shape_paragraph(&spec, TextWidthConstraint::Tight(pt(cw.max.get() * 0.5)));
        assert_eq!(
            narrow.lines.len(),
            1,
            "expected indivisible token {indivisible:?} to stay on 1 line"
        );
        assert_eq!(narrow.lines[0].visible_advance, cw.max);
    }

    // Positive letter_spacing increases total advance and per-glyph advances consistently.
    let mut spaced_style = style;
    spaced_style.letter_spacing = pt(2.0);
    let (tight_runs, tight_base, tight_leading, tight_align) =
        single_run_spec("ABCD", style, 14.0, TextAlign::Start);
    let (spaced_runs, spaced_base, spaced_leading, spaced_align) =
        single_run_spec("ABCD", spaced_style, 14.0, TextAlign::Start);
    let tight_spec = ParagraphSpec {
        base_style: tight_base,
        leading: tight_leading,
        align: tight_align,
        runs: &tight_runs,
    };
    let spaced_spec = ParagraphSpec {
        base_style: spaced_base,
        leading: spaced_leading,
        align: spaced_align,
        runs: &spaced_runs,
    };
    let tight_cw = shaper.measure_content_widths(&tight_spec);
    let spaced_cw = shaper.measure_content_widths(&spaced_spec);
    assert!(spaced_cw.max > tight_cw.max);

    let tight_shaped = shaper.shape_paragraph(&tight_spec, TextWidthConstraint::Unbounded);
    let spaced_shaped = shaper.shape_paragraph(&spaced_spec, TextWidthConstraint::Unbounded);
    assert!(spaced_shaped.width > tight_shaped.width);
    let tight_glyphs = &tight_shaped.lines[0].glyph_runs[0].glyphs;
    let spaced_glyphs = &spaced_shaped.lines[0].glyph_runs[0].glyphs;
    assert_eq!(tight_glyphs.len(), 4);
    assert_eq!(spaced_glyphs.len(), 4);
    let sum_spaced_adv: f32 = spaced_glyphs.iter().map(|g| g.x_advance.get()).sum();
    assert!((sum_spaced_adv - spaced_shaped.lines[0].advance.get()).abs() < 1e-4);
    for idx in 0..4 {
        assert!(
            spaced_glyphs[idx].x_advance > tight_glyphs[idx].x_advance,
            "expected glyph {idx} advance to grow with letter_spacing"
        );
    }

    // Alignment across Start / Center / End on fitting, overflowing, and unbounded widths.
    let align_runs = [ShapingRun {
        text: "Hello",
        style,
        run_index: 0,
        link_index: None,
    }];
    let fit_width = pt(200.0);
    let start_fit = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: style,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &align_runs,
        },
        TextWidthConstraint::Tight(fit_width),
    );
    let center_fit = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: style,
            leading: pt(14.0),
            align: TextAlign::Center,
            runs: &align_runs,
        },
        TextWidthConstraint::Tight(fit_width),
    );
    let end_fit = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: style,
            leading: pt(14.0),
            align: TextAlign::End,
            runs: &align_runs,
        },
        TextWidthConstraint::Tight(fit_width),
    );
    let line_w = start_fit.lines[0].visible_advance.get();
    assert_eq!(start_fit.lines[0].offset_x, Pt::ZERO);
    assert!((center_fit.lines[0].offset_x.get() - (200.0 - line_w) * 0.5).abs() < 1e-4);
    assert!((end_fit.lines[0].offset_x.get() - (200.0 - line_w)).abs() < 1e-4);
    assert_eq!(
        center_fit.lines[0].glyph_runs[0].x,
        center_fit.lines[0].offset_x
    );
    assert_eq!(end_fit.lines[0].glyph_runs[0].x, end_fit.lines[0].offset_x);

    // Overflowing lines anchor at 0pt for Start, Center, and End.
    let overflow_max = pt(line_w * 0.5);
    for align in [TextAlign::Start, TextAlign::Center, TextAlign::End] {
        let overflowed = shaper.shape_paragraph(
            &ParagraphSpec {
                base_style: style,
                leading: pt(14.0),
                align,
                runs: &align_runs,
            },
            TextWidthConstraint::Tight(overflow_max),
        );
        assert_eq!(overflowed.lines.len(), 1);
        assert_eq!(overflowed.lines[0].offset_x, Pt::ZERO);
        assert_eq!(overflowed.lines[0].glyph_runs[0].x, Pt::ZERO);
    }

    // Unbounded multi-line alignment offsets shorter lines against the longest line.
    let multi_runs = [ShapingRun {
        text: "Hi\nMuch wider line",
        style,
        run_index: 0,
        link_index: None,
    }];
    let unbounded_center = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: style,
            leading: pt(14.0),
            align: TextAlign::Center,
            runs: &multi_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(unbounded_center.lines.len(), 2);
    assert!(unbounded_center.lines[0].offset_x.is_positive());
    assert_eq!(unbounded_center.lines[1].offset_x, Pt::ZERO);

    // Explicit newlines: "a\nb" and "a\n" both produce 2 lines with exact height == lines.len() * leading.
    for text in ["a\nb", "a\n"] {
        let (runs, base_style, leading, align) =
            single_run_spec(text, style, 15.0, TextAlign::Start);
        let shaped = shaper.shape_paragraph(
            &ParagraphSpec {
                base_style,
                leading,
                align,
                runs: &runs,
            },
            TextWidthConstraint::Unbounded,
        );
        assert_eq!(shaped.lines.len(), 2, "expected 2 lines for {text:?}");
        assert_eq!(shaped.height, pt(30.0));
        assert_eq!(shaped.lines[0].top, Pt::ZERO);
        assert_eq!(shaped.lines[0].height, pt(15.0));
        assert_eq!(shaped.lines[1].top, pt(15.0));
        assert_eq!(shaped.lines[1].height, pt(15.0));
        assert_eq!(shaped.first_baseline(), Some(shaped.lines[0].baseline));
    }

    // Empty runs `[]` and all-empty runs `[""]` return 0 lines and 0pt width/height.
    let empty_slices: &[&[ShapingRun<'_>]] = &[
        &[],
        &[ShapingRun {
            text: "",
            style,
            run_index: 0,
            link_index: None,
        }],
    ];
    for empty_runs in empty_slices {
        let empty_spec = ParagraphSpec {
            base_style: style,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: empty_runs,
        };
        assert_eq!(
            shaper.measure_content_widths(&empty_spec),
            ContentWidths {
                min: Pt::ZERO,
                max: Pt::ZERO
            }
        );
        let empty_shaped =
            shaper.shape_paragraph(&empty_spec, TextWidthConstraint::Tight(pt(100.0)));
        assert_eq!(empty_shaped.text, "");
        assert_eq!(empty_shaped.width, Pt::ZERO);
        assert_eq!(empty_shaped.height, Pt::ZERO);
        assert!(empty_shaped.lines.is_empty());
        assert_eq!(empty_shaped.first_baseline(), None);
        assert!(empty_shaped.missing_glyphs.is_empty());
    }

    // Empty `measure_text` still returns font metrics with 0pt width.
    let empty_measured = shaper.measure_text("", &measure_style(&families, 10.0));
    assert_eq!(empty_measured.width, Pt::ZERO);
    assert!(empty_measured.ascent.is_positive());
    assert!(empty_measured.descent.is_positive());
    assert_eq!(empty_measured.cap_height, pt(7.2));
    assert!(empty_measured.missing_glyphs.is_empty());
}

// ---------------------------------------------------------------------------
// Scenario 4: Rich inline runs, ligature text_range, kerning across brush
//             splits, and sup leading invariance
// ---------------------------------------------------------------------------

#[test]
fn scenario_4_rich_runs_ligatures_kerning_and_superscript_leading_invariance() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let sans = ["Instrument Sans"];
    let mono = ["JetBrains Mono"];

    let regular = sans_run_style(&sans, 10.0);
    let mut bold = regular;
    bold.weight = 700;
    let mut italic = regular;
    italic.italic = true;
    let mono_small = sans_run_style(&mono, 8.0);

    // Mixed bold / italic / mono span resolves exact (blob_id, face_index) and run_index.
    let rich_runs = [
        ShapingRun {
            text: "Normal ",
            style: regular,
            run_index: 10,
            link_index: None,
        },
        ShapingRun {
            text: "Bold ",
            style: bold,
            run_index: 20,
            link_index: None,
        },
        ShapingRun {
            text: "Italic ",
            style: italic,
            run_index: 30,
            link_index: None,
        },
        ShapingRun {
            text: "Mono",
            style: mono_small,
            run_index: 40,
            link_index: None,
        },
    ];
    let rich = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &rich_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(rich.lines.len(), 1);
    let gr = &rich.lines[0].glyph_runs;
    assert_eq!(gr.len(), 4);
    // Registration order in DEFAULT_LATIN_FONTS:
    // 0: Instrument Sans Variable, 1: Instrument Sans Italic Variable,
    // 2: JetBrains Mono Variable, 3: JetBrains Mono Italic Variable,
    // 4: Newsreader Variable, 5: Newsreader Italic Variable
    assert_eq!(
        (
            gr[0].run_index,
            gr[0].blob_id,
            gr[0].face_index,
            gr[0].font_size
        ),
        (10, FontBlobId::new(0), 0, pt(10.0))
    );
    assert!(gr[0].variations.is_empty());
    assert_eq!(
        (
            gr[1].run_index,
            gr[1].blob_id,
            gr[1].face_index,
            gr[1].font_size
        ),
        (20, FontBlobId::new(0), 0, pt(10.0))
    );
    assert_eq!(
        gr[1].variations,
        vec![FontVariationCoord::from_canonical(*b"wght", 700.0)]
    );
    assert_eq!(
        (
            gr[2].run_index,
            gr[2].blob_id,
            gr[2].face_index,
            gr[2].font_size
        ),
        (30, FontBlobId::new(1), 0, pt(10.0))
    );
    assert!(gr[2].variations.is_empty());
    assert_eq!(
        (
            gr[3].run_index,
            gr[3].blob_id,
            gr[3].face_index,
            gr[3].font_size
        ),
        (40, FontBlobId::new(2), 0, pt(8.0))
    );
    assert!(gr[3].variations.is_empty());
    for run in gr {
        assert!(run.underline_offset.is_positive());
        assert!(run.underline_thickness.is_positive());
    }

    // Inline span size/font changes keep the line's top/height/baseline identical to base_style.
    let (plain_runs, plain_base, plain_leading, plain_align) =
        single_run_spec("Normal", regular, 14.0, TextAlign::Start);
    let plain = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: plain_base,
            leading: plain_leading,
            align: plain_align,
            runs: &plain_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(rich.lines[0].top, plain.lines[0].top);
    assert_eq!(rich.lines[0].height, plain.lines[0].height);
    assert_eq!(rich.lines[0].baseline, plain.lines[0].baseline);

    // Ligature word "office": "ffi" forms one ligature glyph with merged byte range 1..4.
    let (office_runs, office_base, office_leading, office_align) =
        single_run_spec("office", regular, 14.0, TextAlign::Start);
    let office = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: office_base,
            leading: office_leading,
            align: office_align,
            runs: &office_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    let office_glyphs = &office.lines[0].glyph_runs[0].glyphs;
    assert_eq!(
        office_glyphs.len(),
        4,
        "expected 'o', 'ffi', 'c', 'e' (4 glyphs) for 'office'"
    );
    assert_eq!(office_glyphs[0].text_range, 0..1);
    assert_eq!(office_glyphs[1].text_range, 1..4);
    assert_eq!(&office.text[office_glyphs[1].text_range.clone()], "ffi");
    assert_eq!(office_glyphs[2].text_range, 4..5);
    assert_eq!(office_glyphs[3].text_range, 5..6);

    // Mid-ligature brush split on "fi" merges full range 0..2 and attributes to logical-first run_index.
    let (fi_unsplit_runs, fi_base, fi_leading, fi_align) =
        single_run_spec("fi", regular, 14.0, TextAlign::Start);
    let fi_unsplit = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: fi_base,
            leading: fi_leading,
            align: fi_align,
            runs: &fi_unsplit_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    let fi_split_runs = [
        ShapingRun {
            text: "f",
            style: regular,
            run_index: 7,
            link_index: None,
        },
        ShapingRun {
            text: "i",
            style: regular,
            run_index: 8,
            link_index: None,
        },
    ];
    let fi_split = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &fi_split_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(fi_unsplit.lines[0].glyph_runs[0].glyphs.len(), 1);
    assert_eq!(fi_split.lines[0].glyph_runs.len(), 1);
    let split_lig_run = &fi_split.lines[0].glyph_runs[0];
    assert_eq!(split_lig_run.run_index, 7);
    assert_eq!(split_lig_run.glyphs.len(), 1);
    assert_eq!(split_lig_run.glyphs[0].text_range, 0..2);
    assert_eq!(
        &fi_split.text[split_lig_run.glyphs[0].text_range.clone()],
        "fi"
    );
    assert_eq!(
        split_lig_run.glyphs[0].id,
        fi_unsplit.lines[0].glyph_runs[0].glyphs[0].id
    );
    assert_eq!(fi_split.width, fi_unsplit.width);

    // Mid-ligature brush split inside "office" ("of" + "fice") assigns "ffi" (1..4) to logical-first run 3.
    let office_split_runs = [
        ShapingRun {
            text: "of",
            style: regular,
            run_index: 3,
            link_index: None,
        },
        ShapingRun {
            text: "fice",
            style: regular,
            run_index: 4,
            link_index: None,
        },
    ];
    let office_split = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &office_split_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(office_split.lines[0].glyph_runs.len(), 2);
    let run_a = &office_split.lines[0].glyph_runs[0];
    let run_b = &office_split.lines[0].glyph_runs[1];
    assert_eq!(run_a.run_index, 3);
    assert_eq!(run_b.run_index, 4);
    assert_eq!(run_a.glyphs.len(), 2);
    assert_eq!(run_a.glyphs[0].text_range, 0..1);
    assert_eq!(run_a.glyphs[1].text_range, 1..4);
    assert_eq!(
        &office_split.text[run_a.glyphs[1].text_range.clone()],
        "ffi"
    );
    assert_eq!(run_b.glyphs.len(), 2);
    assert_eq!(run_b.glyphs[0].text_range, 4..5);
    assert_eq!(run_b.glyphs[1].text_range, 5..6);
    assert_eq!(office_split.width, office.width);

    // Kerning pair "A" + "V" split across distinct run_indexes retains kerning.
    let width_a = shaper.measure_text("A", &measure_style(&sans, 10.0)).width;
    let width_v = shaper.measure_text("V", &measure_style(&sans, 10.0)).width;
    let av_unsplit = shaper.measure_text("AV", &measure_style(&sans, 10.0)).width;
    assert!(
        av_unsplit.get() < width_a.get() + width_v.get(),
        "expected Instrument Sans to kern 'AV'"
    );
    let av_split_runs = [
        ShapingRun {
            text: "A",
            style: regular,
            run_index: 1,
            link_index: None,
        },
        ShapingRun {
            text: "V",
            style: regular,
            run_index: 2,
            link_index: None,
        },
    ];
    let av_split = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &av_split_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(av_split.lines[0].glyph_runs.len(), 2);
    assert_eq!(av_split.lines[0].glyph_runs[0].run_index, 1);
    assert_eq!(av_split.lines[0].glyph_runs[1].run_index, 2);
    assert_eq!(av_split.width, av_unsplit);

    // Superscript leading invariance on first, middle, and last lines.
    let base_runs = [ShapingRun {
        text: "First line\nMiddle line\nLast line",
        style: regular,
        run_index: 0,
        link_index: None,
    }];
    let baseline_para = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &base_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(baseline_para.lines.len(), 3);

    let mut sup_style = regular;
    sup_style.superscript = true;

    let sup_runs = [
        ShapingRun {
            text: "First line",
            style: regular,
            run_index: 0,
            link_index: None,
        },
        ShapingRun {
            text: "1",
            style: sup_style,
            run_index: 1,
            link_index: None,
        },
        ShapingRun {
            text: "\nMiddle line",
            style: regular,
            run_index: 2,
            link_index: None,
        },
        ShapingRun {
            text: "2",
            style: sup_style,
            run_index: 3,
            link_index: None,
        },
        ShapingRun {
            text: "\nLast line",
            style: regular,
            run_index: 4,
            link_index: None,
        },
        ShapingRun {
            text: "3",
            style: sup_style,
            run_index: 5,
            link_index: None,
        },
    ];
    let sup_para = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &sup_runs,
        },
        TextWidthConstraint::Unbounded,
    );

    assert_eq!(sup_para.lines.len(), 3);
    assert_eq!(sup_para.height, baseline_para.height);

    let expected_sup_size = pt(10.0 * SUPERSCRIPT_SIZE_SCALE);
    for (line_idx, (sup_line, base_line)) in
        sup_para.lines.iter().zip(&baseline_para.lines).enumerate()
    {
        assert_eq!(sup_line.top, base_line.top, "line {line_idx} top changed");
        assert_eq!(
            sup_line.height, base_line.height,
            "line {line_idx} height changed"
        );
        assert_eq!(
            sup_line.baseline, base_line.baseline,
            "line {line_idx} baseline changed"
        );

        let expected_sup_run_idx = u32::try_from(line_idx * 2 + 1).unwrap();
        let sup_glyph_run = sup_line
            .glyph_runs
            .iter()
            .find(|run| run.run_index == expected_sup_run_idx)
            .unwrap();
        assert_eq!(sup_glyph_run.font_size, expected_sup_size);
        let expected_baseline_y =
            pt(base_line.baseline.get() - 10.0 * SUPERSCRIPT_BASELINE_SHIFT_RATIO);
        assert_eq!(sup_glyph_run.baseline_y, expected_baseline_y);
    }
}

// ---------------------------------------------------------------------------
// Scenario 5: Per-line inline link span tracking
// ---------------------------------------------------------------------------

#[test]
fn scenario_5_per_line_inline_link_span_tracking() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let sans = ["Instrument Sans"];

    let regular = sans_run_style(&sans, 10.0);
    let mut bold = regular;
    bold.weight = 700;

    // (a) Single link spanning multiple styled runs on one line and wrapped across two lines.
    let link_runs = [
        ShapingRun {
            text: "Visit ",
            style: regular,
            run_index: 0,
            link_index: Some(0),
        },
        ShapingRun {
            text: "our site",
            style: bold,
            run_index: 1,
            link_index: Some(0),
        },
        ShapingRun {
            text: " now",
            style: regular,
            run_index: 2,
            link_index: Some(0),
        },
    ];
    let link_spec = ParagraphSpec {
        base_style: regular,
        leading: pt(14.0),
        align: TextAlign::Start,
        runs: &link_runs,
    };

    let single_line = shaper.shape_paragraph(&link_spec, TextWidthConstraint::Unbounded);
    assert_eq!(single_line.lines.len(), 1);
    assert_eq!(single_line.lines[0].link_spans.len(), 1);
    let merged = single_line.lines[0].link_spans[0];
    assert_eq!(merged.link_index, 0);
    assert_eq!(merged.rect.x(), Pt::ZERO);
    assert_eq!(merged.rect.y(), Pt::ZERO);
    assert_eq!(merged.rect.height(), pt(14.0));
    assert_eq!(merged.rect.width(), single_line.lines[0].visible_advance);

    // Narrow width forcing a wrap after "Visit our " so line 0 has hanging wrap-trailing space.
    let wrap_width = pt(single_line.width.get() * 0.55);
    let wrapped = shaper.shape_paragraph(&link_spec, TextWidthConstraint::Tight(wrap_width));
    assert_eq!(wrapped.lines.len(), 2);

    let line0 = &wrapped.lines[0];
    let line1 = &wrapped.lines[1];
    assert!(
        line0.advance > line0.visible_advance,
        "expected hanging wrap-trailing whitespace on line 0"
    );
    assert_eq!(line0.link_spans.len(), 1);
    assert_eq!(line0.link_spans[0].link_index, 0);
    assert_eq!(line0.link_spans[0].rect.x(), Pt::ZERO);
    assert_eq!(line0.link_spans[0].rect.y(), Pt::ZERO);
    assert_eq!(line0.link_spans[0].rect.height(), pt(14.0));
    assert_eq!(line0.link_spans[0].rect.width(), line0.visible_advance);
    assert!(line0.link_spans[0].rect.width() < line0.advance);

    assert_eq!(line1.link_spans.len(), 1);
    assert_eq!(line1.link_spans[0].link_index, 0);
    assert_eq!(line1.link_spans[0].rect.x(), Pt::ZERO);
    assert_eq!(line1.link_spans[0].rect.y(), pt(14.0));
    assert_eq!(line1.link_spans[0].rect.height(), pt(14.0));
    assert_eq!(line1.link_spans[0].rect.width(), line1.visible_advance);

    // (b) Two adjacent distinct links keep separate non-overlapping horizontal rects.
    let adjacent_runs = [
        ShapingRun {
            text: "First",
            style: regular,
            run_index: 0,
            link_index: Some(0),
        },
        ShapingRun {
            text: "Second",
            style: regular,
            run_index: 1,
            link_index: Some(1),
        },
    ];
    let adjacent = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &adjacent_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(adjacent.lines.len(), 1);
    let spans = &adjacent.lines[0].link_spans;
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].link_index, 0);
    assert_eq!(spans[1].link_index, 1);
    assert_eq!(spans[0].rect.x(), Pt::ZERO);
    assert!(spans[0].rect.width().is_positive());
    assert!(spans[1].rect.width().is_positive());
    assert!(spans[0].rect.right().unwrap() <= spans[1].rect.x());

    // Adjacent links stay non-overlapping and offset accurately under Center alignment.
    let centered_adjacent = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Center,
            runs: &adjacent_runs,
        },
        TextWidthConstraint::Tight(pt(200.0)),
    );
    let c_spans = &centered_adjacent.lines[0].link_spans;
    assert_eq!(c_spans.len(), 2);
    assert_eq!(c_spans[0].rect.x(), centered_adjacent.lines[0].offset_x);
    assert!(c_spans[0].rect.x().is_positive());
    assert!(c_spans[0].rect.right().unwrap() <= c_spans[1].rect.x());

    // Intervening non-link splits runs that share the same link_index.
    let separated_runs = [
        ShapingRun {
            text: "A",
            style: regular,
            run_index: 0,
            link_index: Some(0),
        },
        ShapingRun {
            text: " and ",
            style: regular,
            run_index: 1,
            link_index: None,
        },
        ShapingRun {
            text: "B",
            style: regular,
            run_index: 2,
            link_index: Some(0),
        },
    ];
    let separated = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &separated_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(separated.lines[0].link_spans.len(), 2);
    assert!(
        separated.lines[0].link_spans[0].rect.right().unwrap()
            < separated.lines[0].link_spans[1].rect.x()
    );

    // (c) RTL wrapped link: wrap-trailing space hangs off the LEFT edge and must be trimmed
    // from rect.x() without truncating the visible RTL glyphs on the right.
    let mut rtl_fonts = FontSet::new();
    rtl_fonts.register(build_synthetic_arabic_font()).unwrap();
    let rtl_shaper = TextShaper::new(&rtl_fonts);
    let arabic_families = ["Test Arabic"];
    let arabic_style = sans_run_style(&arabic_families, 10.0);
    // Two 3-letter Arabic words ("ابت ابت"): each glyph + space is 6.0pt wide (JetBrains Mono metrics).
    // At max_width = 30pt: line 0 is "ابت " (advance 24pt, visible 18pt, hanging 6pt on the left).
    let rtl_text = "\u{0627}\u{0628}\u{062A} \u{0627}\u{0628}\u{062A}";
    let rtl_runs = [ShapingRun {
        text: rtl_text,
        style: arabic_style,
        run_index: 0,
        link_index: Some(0),
    }];

    // RTL Start alignment (right-aligned inside 30pt): hanging space is [6pt, 12pt],
    // visible RTL glyphs span [12pt, 30pt].
    let rtl_start = rtl_shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: arabic_style,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &rtl_runs,
        },
        TextWidthConstraint::Tight(pt(30.0)),
    );
    assert!(rtl_start.missing_glyphs.is_empty());
    assert_eq!(rtl_start.lines.len(), 2);

    let rtl_l0 = &rtl_start.lines[0];
    let rtl_l1 = &rtl_start.lines[1];
    let hanging = pt(rtl_l0.advance.get() - rtl_l0.visible_advance.get());
    assert!(
        hanging.is_positive(),
        "expected left hanging space on RTL line 0"
    );
    assert_eq!(rtl_l0.advance, pt(24.0));
    assert_eq!(rtl_l0.visible_advance, pt(18.0));
    assert_eq!(rtl_l0.offset_x, pt(6.0));

    // Confirm RTL visual ordering: space (byte 6..7) is leftmost, Alef (byte 0..2) is rightmost.
    let rtl_glyphs = &rtl_l0.glyph_runs[0].glyphs;
    assert_eq!(rtl_glyphs.len(), 4);
    assert_eq!(&rtl_start.text[rtl_glyphs[0].text_range.clone()], " ");
    assert_eq!(
        &rtl_start.text[rtl_glyphs[3].text_range.clone()],
        "\u{0627}"
    );

    assert_eq!(rtl_l0.link_spans.len(), 1);
    let rtl_span0 = rtl_l0.link_spans[0];
    assert_eq!(rtl_span0.link_index, 0);
    assert_eq!(rtl_span0.rect.x(), pt(12.0));
    assert_eq!(rtl_span0.rect.y(), Pt::ZERO);
    assert_eq!(rtl_span0.rect.width(), pt(18.0));
    assert_eq!(rtl_span0.rect.height(), pt(14.0));
    assert_eq!(rtl_span0.rect.right(), Some(pt(30.0)));

    assert_eq!(rtl_l1.link_spans.len(), 1);
    let rtl_span1 = rtl_l1.link_spans[0];
    assert_eq!(rtl_span1.rect.x(), pt(12.0));
    assert_eq!(rtl_span1.rect.y(), pt(14.0));
    assert_eq!(rtl_span1.rect.width(), pt(18.0));
    assert_eq!(rtl_span1.rect.right(), Some(pt(30.0)));

    // RTL End alignment (left-aligned): hanging space is [-6pt, 0pt], visible glyphs span [0pt, 18pt].
    let rtl_end = rtl_shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: arabic_style,
            leading: pt(14.0),
            align: TextAlign::End,
            runs: &rtl_runs,
        },
        TextWidthConstraint::Tight(pt(30.0)),
    );
    assert_eq!(rtl_end.lines.len(), 2);
    assert_eq!(rtl_end.lines[0].offset_x, pt(-6.0));
    assert_eq!(rtl_end.lines[0].link_spans.len(), 1);
    let rtl_end_span0 = rtl_end.lines[0].link_spans[0];
    assert_eq!(rtl_end_span0.rect.x(), Pt::ZERO);
    assert_eq!(rtl_end_span0.rect.width(), pt(18.0));
    assert_eq!(rtl_end_span0.rect.right(), Some(pt(18.0)));
}

// ---------------------------------------------------------------------------
// Scenario 6: Multi-face CJK .ttc shaping & fallback stack
// ---------------------------------------------------------------------------

#[test]
fn scenario_6_multi_face_cjk_ttc_shaping_and_fallback() {
    let synthetic_cjk = build_synthetic_cjk_font();
    let ttc_bytes = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, &synthetic_cjk]);

    let mut fonts = FontSet::new();
    let faces = fonts.register(ttc_bytes).unwrap();
    assert_eq!(faces.len(), 2);
    assert_eq!(faces[0].blob_id, FontBlobId::new(0));
    assert_eq!(faces[0].face_index, 0);
    assert_eq!(faces[0].family, "Instrument Sans");
    assert_eq!(faces[1].blob_id, FontBlobId::new(0));
    assert_eq!(faces[1].face_index, 1);
    assert_eq!(faces[1].family, "Test CJK");

    let shaper = TextShaper::new(&fonts);
    let fallback_stack = ["Instrument Sans", "Test CJK"];
    let style = sans_run_style(&fallback_stack, 10.0);
    let (runs, base_style, leading, align) =
        single_run_spec("Hi 中文测试", style, 14.0, TextAlign::Start);
    let spec = ParagraphSpec {
        base_style,
        leading,
        align,
        runs: &runs,
    };

    let unbounded = shaper.shape_paragraph(&spec, TextWidthConstraint::Unbounded);
    assert!(unbounded.missing_glyphs.is_empty());
    assert_eq!(unbounded.lines.len(), 1);
    assert_eq!(unbounded.lines[0].glyph_runs.len(), 2);

    let latin_run = &unbounded.lines[0].glyph_runs[0];
    let cjk_run = &unbounded.lines[0].glyph_runs[1];
    assert_eq!(
        (latin_run.blob_id, latin_run.face_index),
        (FontBlobId::new(0), 0)
    );
    assert_eq!(
        (cjk_run.blob_id, cjk_run.face_index),
        (FontBlobId::new(0), 1)
    );
    assert!(latin_run.glyphs.iter().all(|g| g.id != 0));
    assert!(cjk_run.glyphs.iter().all(|g| g.id != 0));
    assert_eq!(cjk_run.glyphs.len(), 4);
    assert_eq!(
        cjk_run
            .glyphs
            .iter()
            .map(|g| &unbounded.text[g.text_range.clone()])
            .collect::<Vec<_>>(),
        vec!["中", "文", "测", "试"]
    );

    // Narrow max_width wraps CJK characters across multiple lines.
    let single_cjk_adv = cjk_run.glyphs[0].x_advance.get();
    let wrapped =
        shaper.shape_paragraph(&spec, TextWidthConstraint::Tight(pt(single_cjk_adv * 2.1)));
    assert!(wrapped.missing_glyphs.is_empty());
    assert!(
        wrapped.lines.len() >= 2,
        "expected CJK text to wrap across multiple lines, got {} line(s)",
        wrapped.lines.len()
    );
    let wrapped_cjk_glyphs: usize = wrapped
        .lines
        .iter()
        .flat_map(|line| line.glyph_runs.iter())
        .filter(|run| run.blob_id == FontBlobId::new(0) && run.face_index == 1)
        .map(|run| {
            assert!(run.glyphs.iter().all(|g| g.id != 0));
            run.glyphs.len()
        })
        .sum();
    assert_eq!(wrapped_cjk_glyphs, 4);
}

// ---------------------------------------------------------------------------
// Scenario 7: MISSING_GLYPH detection & zero false positives
// ---------------------------------------------------------------------------

#[test]
fn scenario_7_missing_glyph_detection_and_zero_false_positives() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let sans = ["Instrument Sans"];
    let style = sans_run_style(&sans, 10.0);
    let ms = measure_style(&sans, 10.0);

    // (a) "Hi 世界!" under Latin-only FontSet.
    let (cjk_runs, cjk_base, cjk_leading, cjk_align) =
        single_run_spec("Hi 世界!", style, 14.0, TextAlign::Start);
    let shaped_cjk = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: cjk_base,
            leading: cjk_leading,
            align: cjk_align,
            runs: &cjk_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    let measured_cjk = shaper.measure_text("Hi 世界!", &ms);
    let expected_cjk_missing = vec![
        MissingGlyph {
            codepoint: '世',
            byte_offset: 3,
            run_index: 0,
        },
        MissingGlyph {
            codepoint: '界',
            byte_offset: 6,
            run_index: 0,
        },
    ];
    assert_eq!(shaped_cjk.missing_glyphs, expected_cjk_missing);
    assert_eq!(measured_cjk.missing_glyphs, expected_cjk_missing);
    assert_eq!(shaped_cjk.missing_glyphs[0].unicode_escape(), "U+4E16");
    assert_eq!(shaped_cjk.missing_glyphs[1].unicode_escape(), "U+754C");
    assert_eq!(
        MissingGlyph {
            codepoint: 'H',
            byte_offset: 0,
            run_index: 0
        }
        .unicode_escape(),
        "U+0048"
    );
    assert_eq!(
        MissingGlyph {
            codepoint: '\u{1F600}',
            byte_offset: 0,
            run_index: 0
        }
        .unicode_escape(),
        "U+1F600"
    );

    // (b) "Hi" under an empty FontSet.
    let empty_fonts = FontSet::new();
    let empty_shaper = TextShaper::new(&empty_fonts);
    let (hi_runs, hi_base, hi_leading, hi_align) =
        single_run_spec("Hi", style, 14.0, TextAlign::Start);
    let shaped_empty = empty_shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: hi_base,
            leading: hi_leading,
            align: hi_align,
            runs: &hi_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    let measured_empty = empty_shaper.measure_text("Hi", &ms);
    let expected_hi_missing = vec![
        MissingGlyph {
            codepoint: 'H',
            byte_offset: 0,
            run_index: 0,
        },
        MissingGlyph {
            codepoint: 'i',
            byte_offset: 1,
            run_index: 0,
        },
    ];
    assert_eq!(shaped_empty.missing_glyphs, expected_hi_missing);
    assert_eq!(measured_empty.missing_glyphs, expected_hi_missing);

    // Unmatched stack with explicit newline skips '\n' from missing_glyphs.
    let newline_empty = empty_shaper.measure_text("A\nB", &ms);
    assert_eq!(
        newline_empty.missing_glyphs,
        vec![
            MissingGlyph {
                codepoint: 'A',
                byte_offset: 0,
                run_index: 0
            },
            MissingGlyph {
                codepoint: 'B',
                byte_offset: 2,
                run_index: 0
            },
        ]
    );

    // (c) "$100\u{00A0}M\nfoo\u{2060}bar" produces zero false MISSING_GLYPH entries.
    let special = "$100\u{00A0}M\nfoo\u{2060}bar";
    let (sp_runs, sp_base, sp_leading, sp_align) =
        single_run_spec(special, style, 14.0, TextAlign::Start);
    let shaped_special = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: sp_base,
            leading: sp_leading,
            align: sp_align,
            runs: &sp_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    let measured_special = shaper.measure_text(special, &ms);
    assert!(
        shaped_special.missing_glyphs.is_empty(),
        "unexpected missing glyphs in shape_paragraph: {:?}",
        shaped_special.missing_glyphs
    );
    assert!(
        measured_special.missing_glyphs.is_empty(),
        "unexpected missing glyphs in measure_text: {:?}",
        measured_special.missing_glyphs
    );
}

// ---------------------------------------------------------------------------
// Scenario 8: Shared cap_height_pt & backend-agnostic FontMeasurer
// ---------------------------------------------------------------------------

#[test]
fn scenario_8_shared_cap_height_and_font_measurer() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let size = pt(10.0);

    // Direct `cap_height_pt` and `FontMeasurer` on bundled Instrument Sans (720/1000),
    // JetBrains Mono (730/1000), and Newsreader (1340/2000).
    let expected_sans = pt(720.0 * (10.0_f32 / 1000.0_f32));
    let expected_mono = pt(730.0 * (10.0_f32 / 1000.0_f32));
    let expected_serif = pt(1340.0 * (10.0_f32 / 2000.0_f32));

    assert_eq!(
        cap_height_pt(&fonts, FontBlobId::new(0), 0, size),
        expected_sans
    );
    assert_eq!(
        cap_height_pt(&fonts, FontBlobId::new(2), 0, size),
        expected_mono
    );
    assert_eq!(
        cap_height_pt(&fonts, FontBlobId::new(4), 0, size),
        expected_serif
    );

    let sans_ms = measure_style(&["Instrument Sans"], 10.0);
    let mono_ms = measure_style(&["JetBrains Mono"], 10.0);
    let serif_ms = measure_style(&["Newsreader"], 10.0);
    assert_eq!(shaper.cap_height_pt(&sans_ms), expected_sans);
    assert_eq!(shaper.measure_text("H", &sans_ms).cap_height, expected_sans);
    assert_eq!(shaper.cap_height_pt(&mono_ms), expected_mono);
    assert_eq!(shaper.measure_text("H", &mono_ms).cap_height, expected_mono);
    assert_eq!(shaper.cap_height_pt(&serif_ms), expected_serif);
    assert_eq!(
        shaper.measure_text("H", &serif_ms).cap_height,
        expected_serif
    );

    // Bit-for-bit parity with `parley::FontMetrics.cap_height` across all 3 bundled variable families.
    let mut font_cx = fonts.to_parley_font_context();
    let mut layout_cx: parley::LayoutContext<()> = parley::LayoutContext::new();
    for (family_name, blob_id) in [
        ("Instrument Sans", FontBlobId::new(0)),
        ("JetBrains Mono", FontBlobId::new(2)),
        ("Newsreader", FontBlobId::new(4)),
    ] {
        let mut builder = layout_cx.ranged_builder(&mut font_cx, "H", 1.0, false);
        builder.push_default(parley::StyleProperty::FontFamily(
            parley::FontFamily::Single(parley::FontFamilyName::named(family_name)),
        ));
        builder.push_default(parley::StyleProperty::FontSize(size.get()));
        let mut layout = builder.build("H");
        layout.break_all_lines(None);
        let parley_cap = layout
            .lines()
            .next()
            .unwrap()
            .runs()
            .next()
            .unwrap()
            .font_metrics()
            .cap_height
            .unwrap();
        let our_cap = cap_height_pt(&fonts, blob_id, 0, size);
        assert_eq!(
            our_cap.get().to_bits(),
            parley_cap.to_bits(),
            "cap_height_pt diverged from parley::FontMetrics.cap_height for {family_name}"
        );
    }

    // Multi-face `.ttc` containing both faces (`7.2pt` on face 0, `7.3pt` on face 1).
    let ttc = pack_ttc(&[DEFAULT_LATIN_FONTS[0].bytes, DEFAULT_LATIN_FONTS[2].bytes]);
    let mut ttc_fonts = FontSet::new();
    ttc_fonts.register(ttc).unwrap();
    let ttc_shaper = TextShaper::new(&ttc_fonts);
    assert_eq!(
        cap_height_pt(&ttc_fonts, FontBlobId::new(0), 0, size),
        expected_sans
    );
    assert_eq!(
        cap_height_pt(&ttc_fonts, FontBlobId::new(0), 1, size),
        expected_mono
    );
    assert_eq!(ttc_shaper.cap_height_pt(&sans_ms), expected_sans);
    assert_eq!(ttc_shaper.cap_height_pt(&mono_ms), expected_mono);

    let fallback = pt(10.0 * CAP_HEIGHT_FALLBACK_RATIO);
    assert_eq!(fallback, pt(7.0));
    assert_eq!(
        cap_height_pt(&ttc_fonts, FontBlobId::new(0), 2, size),
        fallback
    );
    assert_eq!(
        cap_height_pt(&ttc_fonts, FontBlobId::new(99), 0, size),
        fallback
    );
    assert_eq!(cap_height_pt(&fonts, FontBlobId::new(0), 1, size), fallback);

    // Three OS/2 fallback fixtures: OS/2 stripped, OS/2 version downgraded to 1, and sCapHeight = 0.
    let no_os2 = patch_font_without_os2(DEFAULT_LATIN_FONTS[2].bytes, "No OS2 Font");
    let v1_os2 = patch_font_os2_v1(DEFAULT_LATIN_FONTS[2].bytes, "OS2 V1 Font");
    let zero_cap = patch_font_os2_zero_cap_height(DEFAULT_LATIN_FONTS[2].bytes, "Zero Cap Font");

    let mut fallback_fonts = FontSet::new();
    let no_os2_blob = fallback_fonts.register(no_os2).unwrap()[0].blob_id;
    let v1_os2_blob = fallback_fonts.register(v1_os2).unwrap()[0].blob_id;
    let zero_cap_blob = fallback_fonts.register(zero_cap).unwrap()[0].blob_id;
    let fallback_shaper = TextShaper::new(&fallback_fonts);

    for (blob_id, family_name) in [
        (no_os2_blob, "No OS2 Font"),
        (v1_os2_blob, "OS2 V1 Font"),
        (zero_cap_blob, "Zero Cap Font"),
    ] {
        assert_eq!(
            cap_height_pt(&fallback_fonts, blob_id, 0, size),
            fallback,
            "expected 0.70 fallback for {family_name}"
        );
        let query_families = [family_name];
        let style_q = measure_style(&query_families, 10.0);
        assert_eq!(fallback_shaper.cap_height_pt(&style_q), fallback);
        assert_eq!(
            fallback_shaper.measure_text("H", &style_q).cap_height,
            fallback
        );
    }

    // Missing family query falls back to exact `size * 0.70`.
    let missing_ms = measure_style(&["Nonexistent Family"], 10.0);
    assert_eq!(shaper.cap_height_pt(&missing_ms), fallback);
    assert_eq!(shaper.measure_text("H", &missing_ms).cap_height, fallback);

    // Fallback stack with leading unregistered family resolves the first registered family.
    let fallback_stack_ms = measure_style(&["Missing Primary", "Instrument Sans"], 10.0);
    assert_eq!(shaper.cap_height_pt(&fallback_stack_ms), expected_sans);
    let fallback_measured = shaper.measure_text("Hello", &fallback_stack_ms);
    assert_eq!(fallback_measured.cap_height, expected_sans);
    assert!(fallback_measured.width.is_positive());
    assert!(fallback_measured.missing_glyphs.is_empty());

    // Zero and negative sizes return Pt::ZERO across cap_height_pt and MeasuredText metrics
    // while preserving accurate missing_glyphs detection.
    for non_positive_size in [Pt::ZERO, pt(-10.0)] {
        assert_eq!(
            cap_height_pt(&fonts, FontBlobId::new(0), 0, non_positive_size),
            Pt::ZERO
        );
        assert_eq!(
            cap_height_pt(&fonts, FontBlobId::new(6), 0, non_positive_size),
            Pt::ZERO
        );
        assert_eq!(
            cap_height_pt(&ttc_fonts, FontBlobId::new(0), 1, non_positive_size),
            Pt::ZERO
        );
        assert_eq!(
            cap_height_pt(&fallback_fonts, no_os2_blob, 0, non_positive_size),
            Pt::ZERO
        );
        assert_eq!(
            cap_height_pt(&fonts, FontBlobId::new(99), 0, non_positive_size),
            Pt::ZERO
        );

        let non_pos_style = TextMeasureStyle {
            families: &["Instrument Sans"],
            size: non_positive_size,
            weight: 400,
            italic: false,
            letter_spacing: pt(2.0),
            tnum: false,
        };
        assert_eq!(shaper.cap_height_pt(&non_pos_style), Pt::ZERO);

        let empty_non_pos = shaper.measure_text("", &non_pos_style);
        assert_eq!(empty_non_pos.width, Pt::ZERO);
        assert_eq!(empty_non_pos.ascent, Pt::ZERO);
        assert_eq!(empty_non_pos.descent, Pt::ZERO);
        assert_eq!(empty_non_pos.cap_height, Pt::ZERO);
        assert!(empty_non_pos.missing_glyphs.is_empty());

        let latin_non_pos = shaper.measure_text("Hello", &non_pos_style);
        assert_eq!(latin_non_pos.width, Pt::ZERO);
        assert_eq!(latin_non_pos.ascent, Pt::ZERO);
        assert_eq!(latin_non_pos.descent, Pt::ZERO);
        assert_eq!(latin_non_pos.cap_height, Pt::ZERO);
        assert!(latin_non_pos.missing_glyphs.is_empty());

        let missing_non_pos = shaper.measure_text("Hi 世界!", &non_pos_style);
        assert_eq!(missing_non_pos.width, Pt::ZERO);
        assert_eq!(missing_non_pos.ascent, Pt::ZERO);
        assert_eq!(missing_non_pos.descent, Pt::ZERO);
        assert_eq!(missing_non_pos.cap_height, Pt::ZERO);
        assert_eq!(
            missing_non_pos.missing_glyphs,
            vec![
                MissingGlyph {
                    codepoint: '世',
                    byte_offset: 3,
                    run_index: 0,
                },
                MissingGlyph {
                    codepoint: '界',
                    byte_offset: 6,
                    run_index: 0,
                },
            ]
        );

        let missing_family_non_pos = TextMeasureStyle {
            families: &["Nonexistent Family"],
            size: non_positive_size,
            weight: 400,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: false,
        };
        assert_eq!(shaper.cap_height_pt(&missing_family_non_pos), Pt::ZERO);
        let unreg_non_pos = shaper.measure_text("Hi", &missing_family_non_pos);
        assert_eq!(unreg_non_pos.width, Pt::ZERO);
        assert_eq!(unreg_non_pos.ascent, Pt::ZERO);
        assert_eq!(unreg_non_pos.descent, Pt::ZERO);
        assert_eq!(unreg_non_pos.cap_height, Pt::ZERO);
        assert_eq!(unreg_non_pos.missing_glyphs.len(), 2);
    }

    // Verify backend-agnostic mock `impl FontMeasurer` without FontSet or parley imports.
    mock_measurer_isolated::verify_mock_font_measurer();
}

/// Isolated module proving `FontMeasurer` can be implemented and consumed with zero
/// `FontSet` or `parley` imports.
mod mock_measurer_isolated {
    use crate::geometry::Pt;
    use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle};

    struct FixedCharWidthMeasurer {
        char_width_ratio: f32,
    }

    impl FontMeasurer for FixedCharWidthMeasurer {
        fn measure_text(&self, text: &str, style: &TextMeasureStyle<'_>) -> MeasuredText {
            let count = text.chars().count() as f32;
            let width = style
                .size
                .checked_mul(self.char_width_ratio * count)
                .unwrap_or(Pt::ZERO);
            let ascent = style.size.checked_mul(0.8).unwrap_or(Pt::ZERO);
            let descent = style.size.checked_mul(0.2).unwrap_or(Pt::ZERO);
            let cap_height = self.cap_height_pt(style);
            let missing_glyphs = text
                .char_indices()
                .filter(|(_, ch)| !ch.is_ascii())
                .map(|(byte_offset, codepoint)| MissingGlyph {
                    codepoint,
                    byte_offset,
                    run_index: 0,
                })
                .collect();
            MeasuredText {
                width,
                ascent,
                descent,
                cap_height,
                missing_glyphs,
            }
        }

        fn cap_height_pt(&self, style: &TextMeasureStyle<'_>) -> Pt {
            style.size.checked_mul(0.75).unwrap_or(Pt::ZERO)
        }
    }

    fn measure_via_trait_object(
        measurer: &dyn FontMeasurer,
        text: &str,
        style: &TextMeasureStyle<'_>,
    ) -> MeasuredText {
        measurer.measure_text(text, style)
    }

    pub(super) fn verify_mock_font_measurer() {
        let mock = FixedCharWidthMeasurer {
            char_width_ratio: 0.6,
        };
        let families = ["Mock Sans"];
        let style = TextMeasureStyle {
            families: &families,
            size: Pt::new("size", 10.0).unwrap(),
            weight: 400,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let measured = measure_via_trait_object(&mock, "1234", &style);
        assert_eq!(measured.width, Pt::new("w", 24.0).unwrap());
        assert_eq!(measured.ascent, Pt::new("a", 8.0).unwrap());
        assert_eq!(measured.descent, Pt::new("d", 2.0).unwrap());
        assert_eq!(measured.cap_height, Pt::new("c", 7.5).unwrap());
        assert!(measured.missing_glyphs.is_empty());

        let empty_wrapped = mock.wrap_text("", &style, Pt::new("w", 20.0).unwrap());
        assert!(empty_wrapped.lines.is_empty());
        assert!(empty_wrapped.missing_glyphs.is_empty());

        let default_wrapped = mock.wrap_text("Hello World", &style, Pt::new("w", 20.0).unwrap());
        let expected_m = mock.measure_text("Hello World", &style);
        assert_eq!(default_wrapped.lines.len(), 1);
        assert_eq!(default_wrapped.lines[0].text, "Hello World");
        assert_eq!(default_wrapped.lines[0].width, expected_m.width);
        assert_eq!(default_wrapped.lines[0].ascent, expected_m.ascent);
        assert_eq!(default_wrapped.lines[0].descent, expected_m.descent);
        assert_eq!(default_wrapped.lines[0].cap_height, expected_m.cap_height);
        assert_eq!(default_wrapped.missing_glyphs, expected_m.missing_glyphs);
    }
}

#[test]
fn shaped_paragraph_struct_fields_and_first_baseline_round_trip() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let sans = ["Instrument Sans"];
    let style = sans_run_style(&sans, 12.0);
    let runs = [ShapingRun {
        text: "Hello",
        style,
        run_index: 0,
        link_index: None,
    }];
    let shaped: ShapedParagraph = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: style,
            leading: pt(16.0),
            align: TextAlign::Start,
            runs: &runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(shaped.text, "Hello");
    assert_eq!(shaped.lines.len(), 1);
    assert_eq!(shaped.lines[0].text_range, 0..5);
    assert_eq!(shaped.first_baseline(), Some(shaped.lines[0].baseline));
    assert_eq!(shaped.lines[0].glyph_runs[0].glyphs.len(), 5);
    assert!(
        shaped.lines[0].glyph_runs[0]
            .glyphs
            .iter()
            .all(|g| g.x_offset == Pt::ZERO && g.y_offset == Pt::ZERO)
    );
}

#[test]
fn non_positive_leading_and_superscript_size_clamp_consistently() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let sans = ["Instrument Sans"];

    let regular = sans_run_style(&sans, 10.0);
    let mut neg_sup = sans_run_style(&sans, -8.0);
    neg_sup.superscript = true;

    let runs = [
        ShapingRun {
            text: "Base",
            style: regular,
            run_index: 0,
            link_index: Some(0),
        },
        ShapingRun {
            text: "1",
            style: neg_sup,
            run_index: 1,
            link_index: None,
        },
    ];
    let shaped = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: regular,
            leading: pt(-14.0),
            align: TextAlign::Start,
            runs: &runs,
        },
        TextWidthConstraint::Unbounded,
    );

    assert_eq!(shaped.lines.len(), 1);
    assert_eq!(shaped.height, Pt::ZERO);
    let line = &shaped.lines[0];
    assert_eq!(line.top, Pt::ZERO);
    assert_eq!(line.height, Pt::ZERO);

    let sup_run = line
        .glyph_runs
        .iter()
        .find(|run| run.run_index == 1)
        .unwrap();
    assert_eq!(sup_run.font_size, Pt::ZERO);
    assert_eq!(sup_run.baseline_y, line.baseline);

    // Clamping negative leading to 0pt preserves valid non-negative link rect construction.
    assert_eq!(line.link_spans.len(), 1);
    assert_eq!(line.link_spans[0].rect.height(), Pt::ZERO);
}

// ---------------------------------------------------------------------------
// S05 Scenario 1: TextWidthConstraint alignment fidelity (Unbounded, Loose, Tight)
// ---------------------------------------------------------------------------

#[test]
fn scenario_9_text_width_constraint_alignment_fidelity_ltr_and_rtl() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let sans = ["Instrument Sans"];
    let style = sans_run_style(&sans, 10.0);

    // (a) LTR multi-line `"Hi\nLonger line"` (linked) under Tight(200), Loose(200), and Unbounded.
    let ltr_runs = [ShapingRun {
        text: "Hi\nLonger line",
        style,
        run_index: 0,
        link_index: Some(0),
    }];
    let ref_ltr = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: style,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &ltr_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert_eq!(ref_ltr.lines.len(), 2);
    let w0 = ref_ltr.lines[0].visible_advance.get();
    let w1 = ref_ltr.lines[1].visible_advance.get();
    assert!(w0 < w1);
    assert!(w1 < 200.0);
    assert_eq!(ref_ltr.width, ref_ltr.lines[1].visible_advance);

    for align in [TextAlign::Start, TextAlign::Center, TextAlign::End] {
        let spec = ParagraphSpec {
            base_style: style,
            leading: pt(14.0),
            align,
            runs: &ltr_runs,
        };
        let tight = shaper.shape_paragraph(&spec, TextWidthConstraint::Tight(pt(200.0)));
        let loose = shaper.shape_paragraph(&spec, TextWidthConstraint::Loose(pt(200.0)));
        let unbounded = shaper.shape_paragraph(&spec, TextWidthConstraint::Unbounded);

        // Fitting Loose(200) matches Unbounded bit-for-bit and stays strictly inside [0, shaped.width].
        assert_eq!(loose, unbounded);
        assert_eq!(tight.width, ref_ltr.width);
        assert_eq!(loose.width, ref_ltr.width);

        let factor = match align {
            TextAlign::Start => 0.0_f32,
            TextAlign::Center => 0.5_f32,
            TextAlign::End => 1.0_f32,
        };
        for (line_idx, line_w) in [w0, w1].into_iter().enumerate() {
            let expected_tight_x = (200.0 - line_w) * factor;
            let expected_loose_x = (w1 - line_w) * factor;

            let tl = &tight.lines[line_idx];
            assert!((tl.offset_x.get() - expected_tight_x).abs() < 1e-4);
            assert_eq!(tl.glyph_runs[0].x, tl.offset_x);
            assert_eq!(tl.link_spans[0].rect.x(), tl.offset_x);
            assert!((tl.link_spans[0].rect.width().get() - tl.visible_advance.get()).abs() < 1e-4);
            assert!(
                (tl.link_spans[0].rect.right().unwrap().get() - (expected_tight_x + line_w)).abs()
                    < 1e-4
            );

            let ll = &loose.lines[line_idx];
            assert!((ll.offset_x.get() - expected_loose_x).abs() < 1e-4);
            assert_eq!(ll.glyph_runs[0].x, ll.offset_x);
            assert_eq!(ll.link_spans[0].rect.x(), ll.offset_x);
            assert!(ll.link_spans[0].rect.x() >= Pt::ZERO);
            assert!(ll.link_spans[0].rect.right().unwrap().get() <= loose.width.get() + 1e-4);
        }
    }

    // (b) LTR wrapping under Loose(max) wraps at `max` while aligning against `layout.width()`.
    let wrap_runs = [ShapingRun {
        text: "Alpha Beta Gamma",
        style,
        run_index: 0,
        link_index: Some(0),
    }];
    let full_w = shaper
        .shape_paragraph(
            &ParagraphSpec {
                base_style: style,
                leading: pt(14.0),
                align: TextAlign::Start,
                runs: &wrap_runs,
            },
            TextWidthConstraint::Unbounded,
        )
        .width
        .get();
    let loose_wrap_bound = pt(full_w * 0.65);
    let loose_wrapped_end = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: style,
            leading: pt(14.0),
            align: TextAlign::End,
            runs: &wrap_runs,
        },
        TextWidthConstraint::Loose(loose_wrap_bound),
    );
    assert_eq!(loose_wrapped_end.lines.len(), 2);
    assert!(loose_wrapped_end.width < loose_wrap_bound);
    // Widest wrapped line anchors at 0pt; shorter line aligns against `loose_wrapped_end.width`.
    for line in &loose_wrapped_end.lines {
        let expected_x = (loose_wrapped_end.width.get() - line.visible_advance.get()).max(0.0);
        assert!((line.offset_x.get() - expected_x).abs() < 1e-4);
        assert_eq!(line.glyph_runs[0].x, line.offset_x);
        assert_eq!(line.link_spans[0].rect.x(), line.offset_x);
        assert!(
            line.link_spans[0].rect.right().unwrap().get() <= loose_wrapped_end.width.get() + 1e-4
        );
    }

    // (c) Overflowing line under Loose(max): line 0 fits and aligns inside `max`;
    // overflowing line 1 anchors at 0pt for Start, Center, and End.
    let overflow_runs = [ShapingRun {
        text: "Hi\nUnbreakableLongTokenXYZ",
        style,
        run_index: 0,
        link_index: Some(0),
    }];
    let token_w = shaper
        .measure_text("UnbreakableLongTokenXYZ", &measure_style(&sans, 10.0))
        .width
        .get();
    let cap_w = pt(token_w * 0.5);
    assert!(w0 < cap_w.get());
    for align in [TextAlign::Start, TextAlign::Center, TextAlign::End] {
        let shaped = shaper.shape_paragraph(
            &ParagraphSpec {
                base_style: style,
                leading: pt(14.0),
                align,
                runs: &overflow_runs,
            },
            TextWidthConstraint::Loose(cap_w),
        );
        assert_eq!(shaped.lines.len(), 2);
        assert!(shaped.width > cap_w);
        let factor = match align {
            TextAlign::Start => 0.0_f32,
            TextAlign::Center => 0.5_f32,
            TextAlign::End => 1.0_f32,
        };
        let expected_l0_x = (cap_w.get() - shaped.lines[0].visible_advance.get()) * factor;
        assert!((shaped.lines[0].offset_x.get() - expected_l0_x).abs() < 1e-4);
        assert_eq!(shaped.lines[1].offset_x, Pt::ZERO);
        assert_eq!(shaped.lines[1].glyph_runs[0].x, Pt::ZERO);
        assert_eq!(shaped.lines[1].link_spans[0].rect.x(), Pt::ZERO);
    }

    // (d) RTL multi-line and wrapped hanging-space alignment under Tight(200), Loose(200),
    // Loose(30), and Unbounded across Start / Center / End.
    let mut rtl_fonts = FontSet::new();
    rtl_fonts.register(build_synthetic_arabic_font()).unwrap();
    let rtl_shaper = TextShaper::new(&rtl_fonts);
    let arabic_families = ["Test Arabic"];
    let arabic_style = sans_run_style(&arabic_families, 10.0);

    // Line 0: "ا" (6pt), Line 1: "ابت" (18pt).
    let rtl_multi_runs = [ShapingRun {
        text: "\u{0627}\n\u{0627}\u{0628}\u{062A}",
        style: arabic_style,
        run_index: 0,
        link_index: Some(0),
    }];
    for align in [TextAlign::Start, TextAlign::Center, TextAlign::End] {
        let spec = ParagraphSpec {
            base_style: arabic_style,
            leading: pt(14.0),
            align,
            runs: &rtl_multi_runs,
        };
        let tight = rtl_shaper.shape_paragraph(&spec, TextWidthConstraint::Tight(pt(200.0)));
        let loose = rtl_shaper.shape_paragraph(&spec, TextWidthConstraint::Loose(pt(200.0)));
        let unbounded = rtl_shaper.shape_paragraph(&spec, TextWidthConstraint::Unbounded);

        assert_eq!(loose, unbounded);
        assert_eq!(loose.width, pt(18.0));
        assert_eq!(tight.width, pt(18.0));

        // RTL: Start -> right (factor 1.0), Center -> 0.5, End -> left (factor 0.0).
        let factor = match align {
            TextAlign::Start => 1.0_f32,
            TextAlign::Center => 0.5_f32,
            TextAlign::End => 0.0_f32,
        };
        for (line_idx, vis_w) in [6.0_f32, 18.0_f32].into_iter().enumerate() {
            let expected_tight_x = pt((200.0 - vis_w) * factor);
            let expected_loose_x = pt((18.0 - vis_w) * factor);

            assert_eq!(tight.lines[line_idx].offset_x, expected_tight_x);
            assert_eq!(tight.lines[line_idx].glyph_runs[0].x, expected_tight_x);
            assert_eq!(
                tight.lines[line_idx].link_spans[0].rect.x(),
                expected_tight_x
            );

            assert_eq!(loose.lines[line_idx].offset_x, expected_loose_x);
            assert_eq!(loose.lines[line_idx].glyph_runs[0].x, expected_loose_x);
            assert_eq!(
                loose.lines[line_idx].link_spans[0].rect.x(),
                expected_loose_x
            );
            assert!(loose.lines[line_idx].link_spans[0].rect.right().unwrap() <= pt(18.0));
        }
    }

    // RTL wrapped link under Loose(30pt): hanging space trimmed cleanly inside [0, 18pt],
    // while Tight(30pt) aligns against 30pt (Start: [12, 30], Center: [6, 24], End: [0, 18]).
    let rtl_wrap_runs = [ShapingRun {
        text: "\u{0627}\u{0628}\u{062A} \u{0627}\u{0628}\u{062A}",
        style: arabic_style,
        run_index: 0,
        link_index: Some(0),
    }];
    let rtl_loose_start = rtl_shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: arabic_style,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &rtl_wrap_runs,
        },
        TextWidthConstraint::Loose(pt(30.0)),
    );
    assert_eq!(rtl_loose_start.width, pt(18.0));
    assert_eq!(rtl_loose_start.lines.len(), 2);
    assert_eq!(rtl_loose_start.lines[0].offset_x, pt(-6.0));
    assert_eq!(rtl_loose_start.lines[0].link_spans[0].rect.x(), Pt::ZERO);
    assert_eq!(
        rtl_loose_start.lines[0].link_spans[0].rect.right(),
        Some(pt(18.0))
    );
    assert_eq!(rtl_loose_start.lines[1].offset_x, Pt::ZERO);
    assert_eq!(rtl_loose_start.lines[1].link_spans[0].rect.x(), Pt::ZERO);
    assert_eq!(
        rtl_loose_start.lines[1].link_spans[0].rect.right(),
        Some(pt(18.0))
    );

    let rtl_tight_center = rtl_shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: arabic_style,
            leading: pt(14.0),
            align: TextAlign::Center,
            runs: &rtl_wrap_runs,
        },
        TextWidthConstraint::Tight(pt(30.0)),
    );
    assert_eq!(rtl_tight_center.lines[0].offset_x, Pt::ZERO);
    assert_eq!(rtl_tight_center.lines[0].link_spans[0].rect.x(), pt(6.0));
    assert_eq!(
        rtl_tight_center.lines[0].link_spans[0].rect.right(),
        Some(pt(24.0))
    );
    assert_eq!(rtl_tight_center.lines[1].offset_x, pt(6.0));
    assert_eq!(rtl_tight_center.lines[1].link_spans[0].rect.x(), pt(6.0));
    assert_eq!(
        rtl_tight_center.lines[1].link_spans[0].rect.right(),
        Some(pt(24.0))
    );

    // Overflowing RTL single word ("ابت" = 18pt under Tight(10pt) and Loose(10pt)) anchors at 0pt.
    let rtl_overflow_runs = [ShapingRun {
        text: "\u{0627}\u{0628}\u{062A}",
        style: arabic_style,
        run_index: 0,
        link_index: Some(0),
    }];
    for constraint in [
        TextWidthConstraint::Tight(pt(10.0)),
        TextWidthConstraint::Loose(pt(10.0)),
    ] {
        for align in [TextAlign::Start, TextAlign::Center, TextAlign::End] {
            let shaped = rtl_shaper.shape_paragraph(
                &ParagraphSpec {
                    base_style: arabic_style,
                    leading: pt(14.0),
                    align,
                    runs: &rtl_overflow_runs,
                },
                constraint,
            );
            assert_eq!(shaped.lines.len(), 1);
            assert_eq!(shaped.lines[0].offset_x, Pt::ZERO);
            assert_eq!(shaped.lines[0].glyph_runs[0].x, Pt::ZERO);
            assert_eq!(shaped.lines[0].link_spans[0].rect.x(), Pt::ZERO);
        }
    }
}

#[test]
fn shared_format_missing_glyphs_message_deduplicates_and_truncates_after_limit() {
    let mg = |codepoint: char| MissingGlyph {
        codepoint,
        byte_offset: 0,
        run_index: 0,
    };

    assert_eq!(MAX_INLINE_MISSING_GLYPHS, 8);
    assert_eq!(format_missing_glyphs_message(&[]), None);
    assert_eq!(
        format_missing_glyphs_message(&[mg('中'), mg('中')]),
        Some("missing glyph: U+4E2D".to_owned())
    );
    assert_eq!(
        format_missing_glyphs_message(&[mg('★')]),
        Some("missing glyph: U+2605".to_owned())
    );
    assert_eq!(
        format_missing_glyphs_message(&[mg('★'), mg('☆')]),
        Some("missing glyphs: U+2605, U+2606".to_owned())
    );
    assert_eq!(
        format_missing_glyphs_message(&[mg('文'), mg('中'), mg('文')]),
        Some("missing glyphs: U+6587, U+4E2D".to_owned())
    );

    let eight: Vec<MissingGlyph> = ['一', '二', '三', '四', '五', '六', '七', '八']
        .into_iter()
        .map(mg)
        .collect();
    assert_eq!(
        format_missing_glyphs_message(&eight),
        Some(
            "missing glyphs: U+4E00, U+4E8C, U+4E09, U+56DB, U+4E94, U+516D, U+4E03, U+516B"
                .to_owned()
        )
    );

    let mut nine = eight;
    nine.push(mg('一'));
    nine.push(mg('九'));
    assert_eq!(
        format_missing_glyphs_message(&nine),
        Some(
            "missing 9 unique glyphs: U+4E00, U+4E8C, U+4E09, U+56DB, U+4E94, U+516D, U+4E03, U+516B (+1 more)"
                .to_owned()
        )
    );

    let mut ten = nine;
    ten.push(mg('十'));
    assert_eq!(
        format_missing_glyphs_message(&ten),
        Some(
            "missing 10 unique glyphs: U+4E00, U+4E8C, U+4E09, U+56DB, U+4E94, U+516D, U+4E03, U+516B (+2 more)"
                .to_owned()
        )
    );
}

#[test]
fn variable_font_shaping_propagates_canonical_wght_ital_slnt_and_clamps() {
    // 1. Variable font with `wght` 100..=900 (default 400) + `ital` 0..=1 (default 0) + HVAR/gvar.
    let wght_ital_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Ital",
        postscript: "VarItal-Regular",
        os2_weight: Some(400),
        axes: &[
            VariableAxisSpec {
                tag: *b"wght",
                min: 100.0,
                default: 400.0,
                max: 900.0,
            },
            VariableAxisSpec {
                tag: *b"ital",
                min: 0.0,
                default: 0.0,
                max: 1.0,
            },
        ],
        wght_advance_delta: 200,
        wght_outline_dx: 80,
        slant_shear_dx: 160,
        mvar_cpht_delta: None,
    });

    // 2. Variable font with `wght` + `slnt` (-10..=0, narrower than parley's -14 italic synthesis).
    let wght_slnt_clamped_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Slnt Clamp",
        postscript: "VarSlntClamp-Regular",
        os2_weight: Some(400),
        axes: &[
            VariableAxisSpec {
                tag: *b"wght",
                min: 100.0,
                default: 400.0,
                max: 900.0,
            },
            VariableAxisSpec {
                tag: *b"slnt",
                min: -10.0,
                default: 0.0,
                max: 0.0,
            },
        ],
        wght_advance_delta: 160,
        wght_outline_dx: 60,
        slant_shear_dx: 150,
        mvar_cpht_delta: None,
    });

    // 3. Variable font with `slnt` (-14..=0) matching parley's -14 default italic angle.
    let wght_slnt_full_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Slnt Full",
        postscript: "VarSlntFull-Regular",
        os2_weight: Some(400),
        axes: &[VariableAxisSpec {
            tag: *b"slnt",
            min: -14.0,
            default: 0.0,
            max: 0.0,
        }],
        wght_advance_delta: 0,
        wght_outline_dx: 0,
        slant_shear_dx: 150,
        mvar_cpht_delta: None,
    });

    // 4. CFF2 variable `.otf` with `wght` 100..=900 (default 400) + HVAR.
    let cff2_otf = build_variable_cff2_otf("Var CFF2", "VarCFF2-Regular");

    let mut fonts = FontSet::new();
    fonts.register(wght_ital_ttf).unwrap();
    fonts.register(wght_slnt_clamped_ttf).unwrap();
    fonts.register(wght_slnt_full_ttf).unwrap();
    fonts.register(cff2_otf).unwrap();
    let shaper = TextShaper::new(&fonts);

    let shape_one = |family: &str, text: &str, weight: u16, italic: bool| {
        let families = [family];
        let mut style = sans_run_style(&families, 12.0);
        style.weight = weight;
        style.italic = italic;
        let (runs, base_style, leading, align) =
            single_run_spec(text, style, 16.0, TextAlign::Start);
        shaper.shape_paragraph(
            &ParagraphSpec {
                base_style,
                leading,
                align,
                runs: &runs,
            },
            TextWidthConstraint::Unbounded,
        )
    };

    // Default location (400, upright) strips variations to empty Vec.
    let w400 = shape_one("Var Ital", "HELLO", 400, false);
    assert!(w400.missing_glyphs.is_empty());
    assert!(w400.lines[0].glyph_runs[0].variations.is_empty());

    // Weight 700 records canonical wght=700 and genuinely widens shaped advance via HVAR/gvar.
    let w700 = shape_one("Var Ital", "HELLO", 700, false);
    assert_eq!(
        w700.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"wght", 700.0)]
    );
    assert!(
        w700.width > w400.width,
        "expected w700 width ({:?}) > w400 width ({:?})",
        w700.width,
        w400.width
    );

    // Weight 900 and 950 both clamp to wght=900 with identical canonical variations and widths.
    let w900 = shape_one("Var Ital", "HELLO", 900, false);
    let w950 = shape_one("Var Ital", "HELLO", 950, false);
    assert_eq!(
        w900.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"wght", 900.0)]
    );
    assert_eq!(
        w950.lines[0].glyph_runs[0].variations,
        w900.lines[0].glyph_runs[0].variations
    );
    assert_eq!(w950.width, w900.width);
    assert!(w900.width > w700.width);

    // `ital` axis at weight 700 + italic records sorted `[ital=1.0, wght=700.0]`.
    let ital_bold = shape_one("Var Ital", "HELLO", 700, true);
    assert_eq!(
        ital_bold.lines[0].glyph_runs[0].variations,
        vec![
            FontVariationCoord::from_canonical(*b"ital", 1.0),
            FontVariationCoord::from_canonical(*b"wght", 700.0),
        ]
    );

    // `slnt` (-10..=0) clamps parley's -14 italic synthesis to -10.0.
    let slnt_clamped = shape_one("Var Slnt Clamp", "HELLO", 400, true);
    assert_eq!(
        slnt_clamped.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"slnt", -10.0)]
    );

    // `slnt` (-14..=0) preserves -14.0.
    let slnt_full = shape_one("Var Slnt Full", "HELLO", 400, true);
    assert_eq!(
        slnt_full.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"slnt", -14.0)]
    );

    // CFF2 variable font shapes at 400 vs 700 with wider advance at 700.
    let cff2_400 = shape_one("Var CFF2", "AB BA", 400, false);
    let cff2_700 = shape_one("Var CFF2", "AB BA", 700, false);
    assert!(cff2_400.missing_glyphs.is_empty());
    assert!(cff2_400.lines[0].glyph_runs[0].variations.is_empty());
    assert_eq!(
        cff2_700.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"wght", 700.0)]
    );
    assert!(
        cff2_700.width > cff2_400.width,
        "expected CFF2 w700 width ({:?}) > w400 width ({:?})",
        cff2_700.width,
        cff2_400.width
    );
}

#[test]
fn mvar_cpht_cap_height_matches_parley_bit_for_bit_and_guards_zero_upem_and_non_positive() {
    // Variable font with MVAR `cpht` delta (+100 font units at wght=900, so +60 at wght=700).
    let mvar_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var MVAR",
        postscript: "VarMVAR-Regular",
        os2_weight: Some(400),
        axes: &[VariableAxisSpec {
            tag: *b"wght",
            min: 100.0,
            default: 400.0,
            max: 900.0,
        }],
        wght_advance_delta: 0,
        wght_outline_dx: 0,
        slant_shear_dx: 0,
        mvar_cpht_delta: Some(100),
    });

    // Font with negative OS/2 sCapHeight (-50) must fall back to CAP_HEIGHT_FALLBACK_RATIO.
    let neg_cap_ttf = {
        let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[0].bytes);
        strip_variation_tables(&mut tables);
        tables.retain(|(tag, _)| tag != b"name");
        for (tag, data) in &mut tables {
            if tag == b"OS/2" {
                data[88..90].copy_from_slice(&(-50_i16).to_be_bytes());
            }
        }
        tables.push((
            *b"name",
            build_utf16_name_table("Neg Cap", "Regular", "NegCap-Regular"),
        ));
        build_sfnt(version, tables)
    };

    let mut fonts = FontSet::new();
    let mvar_faces = fonts.register(mvar_ttf).unwrap();
    let mvar_blob = mvar_faces[0].blob_id;
    let neg_faces = fonts.register(neg_cap_ttf).unwrap();
    let neg_blob = neg_faces[0].blob_id;
    let shaper = TextShaper::new(&fonts);

    let families = ["Var MVAR"];
    let size = pt(20.0);

    // Compare FontMeasurer::cap_height_pt and measure_text against parley::FontMetrics.cap_height bit-for-bit.
    let mut font_cx = fonts.to_parley_font_context();
    let mut layout_cx: parley::LayoutContext<[u8; 4]> = parley::LayoutContext::new();

    let mut caps = Vec::new();
    for weight in [400_u16, 700, 900] {
        let style = TextMeasureStyle {
            families: &families,
            size,
            weight,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: false,
        };
        let cap_direct = shaper.cap_height_pt(&style);
        let measured = shaper.measure_text("H", &style);
        assert_eq!(cap_direct, measured.cap_height);

        // Query parley directly at the same weight and size.
        let mut builder = layout_cx.ranged_builder(&mut font_cx, "H", 1.0, false);
        builder.push_default(parley::StyleProperty::FontFamily(
            parley::FontFamily::Single(parley::FontFamilyName::named("Var MVAR")),
        ));
        builder.push_default(parley::StyleProperty::FontSize(size.get()));
        builder.push_default(parley::StyleProperty::FontWeight(parley::FontWeight::new(
            f32::from(weight),
        )));
        let mut layout: parley::Layout<[u8; 4]> = builder.build("H");
        layout.break_all_lines(None);
        let parley_cap = layout
            .lines()
            .next()
            .unwrap()
            .runs()
            .next()
            .unwrap()
            .font_metrics()
            .cap_height
            .unwrap();

        assert_eq!(
            cap_direct.get().to_bits(),
            parley_cap.to_bits(),
            "weight {weight}: FontMeasurer cap_height ({}) must match parley ({parley_cap}) bit-for-bit",
            cap_direct.get()
        );
        caps.push(cap_direct);
    }

    // Default cap_height_pt() matches weight 400; MVAR delta strictly increases cap_height at 700 and 900.
    assert_eq!(cap_height_pt(&fonts, mvar_blob, 0, size), caps[0]);
    assert!(
        caps[1] > caps[0],
        "expected MVAR cap_height at 700 ({:?}) > 400 ({:?})",
        caps[1],
        caps[0]
    );
    assert!(
        caps[2] > caps[1],
        "expected MVAR cap_height at 900 ({:?}) > 700 ({:?})",
        caps[2],
        caps[1]
    );

    // Negative sCapHeight falls back to size * CAP_HEIGHT_FALLBACK_RATIO.
    let expected_fallback = pt(size.get() * CAP_HEIGHT_FALLBACK_RATIO);
    assert_eq!(cap_height_pt(&fonts, neg_blob, 0, size), expected_fallback);

    // `head.unitsPerEm == 0` guard: construct a blob with unitsPerEm=0 via raw FontSet?
    // krilla rejects unitsPerEm=0 during FontSet::register (so test metrics.rs directly if unregistrable,
    // or register if accepted).
    let zero_upem_ttf = {
        let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[0].bytes);
        strip_variation_tables(&mut tables);
        tables.retain(|(tag, _)| tag != b"name");
        for (tag, data) in &mut tables {
            if tag == b"head" {
                data[18..20].copy_from_slice(&0_u16.to_be_bytes());
            }
        }
        tables.push((
            *b"name",
            build_utf16_name_table("Zero Upem", "Regular", "ZeroUpem-Regular"),
        ));
        build_sfnt(version, tables)
    };
    let mut upem_fonts = FontSet::new();
    let registered_zero_upem = upem_fonts
        .register(zero_upem_ttf.clone())
        .map(|a| a[0].blob_id);
    match registered_zero_upem {
        Ok(blob_id) => {
            assert_eq!(
                cap_height_pt(&upem_fonts, blob_id, 0, size),
                expected_fallback
            );
        }
        Err(_) => {
            // Even if krilla rejects unitsPerEm=0 at registration, verify metrics helper guard directly.
            assert_eq!(
                crate::text::metrics::cap_height_from_bytes(&zero_upem_ttf, 0, size, &[]),
                expected_fallback
            );
        }
    }
}

#[test]
fn bundled_variable_fonts_shape_continuous_weights_italics_and_match_parley_cap_height() {
    let fonts = default_latin_font_set();
    let shaper = TextShaper::new(&fonts);
    let mut font_cx = fonts.to_parley_font_context();
    let mut layout_cx: parley::LayoutContext<[u8; 4]> = parley::LayoutContext::new();
    let size = pt(12.0);

    let matrix: [(&str, &[u16], FontBlobId, FontBlobId); 3] = [
        (
            "Instrument Sans",
            &[400, 500, 600, 700],
            FontBlobId::new(0),
            FontBlobId::new(1),
        ),
        (
            "JetBrains Mono",
            &[300, 400, 500, 700, 800],
            FontBlobId::new(2),
            FontBlobId::new(3),
        ),
        (
            "Newsreader",
            &[300, 400, 600, 700],
            FontBlobId::new(4),
            FontBlobId::new(5),
        ),
    ];

    for (family, weights, upright_blob, italic_blob) in matrix {
        let families = [family];
        for &italic in &[false, true] {
            let expected_blob = if italic { italic_blob } else { upright_blob };
            for &weight in weights {
                let mut style = sans_run_style(&families, size.get());
                style.weight = weight;
                style.italic = italic;
                let (runs, base_style, leading, align) =
                    single_run_spec("Hello 123", style, 16.0, TextAlign::Start);
                let shaped = shaper.shape_paragraph(
                    &ParagraphSpec {
                        base_style,
                        leading,
                        align,
                        runs: &runs,
                    },
                    TextWidthConstraint::Unbounded,
                );
                assert!(shaped.missing_glyphs.is_empty());
                assert_eq!(shaped.lines.len(), 1);
                let run = &shaped.lines[0].glyph_runs[0];
                assert_eq!(run.blob_id, expected_blob);
                assert_eq!(run.face_index, 0);
                let mut expected_variations = Vec::new();
                if family == "Newsreader" {
                    expected_variations
                        .push(FontVariationCoord::from_canonical(*b"opsz", size.get()));
                }
                if weight != 400 {
                    expected_variations.push(FontVariationCoord::from_canonical(
                        *b"wght",
                        f32::from(weight),
                    ));
                }
                assert_eq!(
                    run.variations, expected_variations,
                    "unexpected canonical variations for {family} weight={weight} italic={italic}"
                );

                // Bit-for-bit `cap_height_pt` parity with `parley::FontMetrics.cap_height`.
                let measure_style = TextMeasureStyle {
                    families: &families,
                    size,
                    weight,
                    italic,
                    letter_spacing: Pt::ZERO,
                    tnum: false,
                };
                let our_cap = shaper.cap_height_pt(&measure_style);
                let measured = shaper.measure_text("H", &measure_style);
                assert_eq!(our_cap, measured.cap_height);

                let opsz = [parley::FontVariation::new(
                    parley::setting::Tag::new(b"opsz"),
                    size.get(),
                )];
                let mut builder = layout_cx.ranged_builder(&mut font_cx, "H", 1.0, false);
                builder.push_default(parley::StyleProperty::FontFamily(
                    parley::FontFamily::Single(parley::FontFamilyName::named(family)),
                ));
                builder.push_default(parley::StyleProperty::FontSize(size.get()));
                builder.push_default(parley::StyleProperty::FontWeight(parley::FontWeight::new(
                    f32::from(weight),
                )));
                builder.push_default(parley::StyleProperty::FontStyle(if italic {
                    parley::FontStyle::Italic
                } else {
                    parley::FontStyle::Normal
                }));
                builder.push_default(parley::StyleProperty::FontVariations(
                    parley::FontVariations::from(&opsz),
                ));
                let mut layout: parley::Layout<[u8; 4]> = builder.build("H");
                layout.break_all_lines(None);
                let parley_cap = layout
                    .lines()
                    .next()
                    .unwrap()
                    .runs()
                    .next()
                    .unwrap()
                    .font_metrics()
                    .cap_height
                    .unwrap();
                assert_eq!(
                    our_cap.get().to_bits(),
                    parley_cap.to_bits(),
                    "cap_height_pt diverged from parley for {family} weight={weight} italic={italic}"
                );
            }
        }
    }
}

#[test]
fn variable_font_auto_opsz_binds_clamps_strips_default_scales_superscript_and_matches_mvar() {
    let mut fonts = default_latin_font_set();
    let opsz_mvar_ttf = build_variable_ttf(&VariableTtfSpec {
        base_bytes: DEFAULT_LATIN_FONTS[0].bytes,
        family: "Var Opsz MVAR",
        postscript: "VarOpszMVAR-Regular",
        os2_weight: Some(400),
        axes: &[VariableAxisSpec {
            tag: *b"opsz",
            min: 6.0,
            default: 18.0,
            max: 72.0,
        }],
        wght_advance_delta: 0,
        wght_outline_dx: 0,
        slant_shear_dx: 0,
        mvar_cpht_delta: Some(120),
    });
    fonts.register(opsz_mvar_ttf).unwrap();
    let shaper = TextShaper::new(&fonts);

    let serif = ["Newsreader"];
    let shape_serif = |text: &str, size: f32, weight: u16, italic: bool, superscript: bool| {
        let style = ShapingRunStyle {
            families: &serif,
            size: pt(size),
            weight,
            italic,
            letter_spacing: Pt::ZERO,
            tnum: false,
            superscript,
        };
        let (runs, base_style, leading, align) =
            single_run_spec(text, style, size * 1.3, TextAlign::Start);
        shaper.shape_paragraph(
            &ParagraphSpec {
                base_style,
                leading,
                align,
                runs: &runs,
            },
            TextWidthConstraint::Unbounded,
        )
    };

    // 1. Newsreader auto-binds opsz=size, strips default (18pt), and clamps to [6, 72].
    let nr_4 = shape_serif("Typography 123", 4.0, 400, false, false);
    let nr_6 = shape_serif("Typography 123", 6.0, 400, false, false);
    let nr_8 = shape_serif("Typography 123", 8.0, 400, false, false);
    let nr_18 = shape_serif("Typography 123", 18.0, 400, false, false);
    let nr_48 = shape_serif("Typography 123", 48.0, 400, false, false);
    let nr_72 = shape_serif("Typography 123", 72.0, 400, false, false);
    let nr_96 = shape_serif("Typography 123", 96.0, 400, false, false);

    assert_eq!(
        nr_4.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"opsz", 6.0)]
    );
    assert_eq!(
        nr_6.lines[0].glyph_runs[0].variations,
        nr_4.lines[0].glyph_runs[0].variations
    );
    assert_eq!(
        nr_8.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"opsz", 8.0)]
    );
    assert!(
        nr_18.lines[0].glyph_runs[0].variations.is_empty(),
        "Newsreader at default opsz=18 and weight=400 must strip variations to empty"
    );
    assert_eq!(
        nr_48.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"opsz", 48.0)]
    );
    assert_eq!(
        nr_72.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"opsz", 72.0)]
    );
    assert_eq!(
        nr_96.lines[0].glyph_runs[0].variations,
        nr_72.lines[0].glyph_runs[0].variations
    );

    // Real optical shaping: Newsreader small-size cut (8pt) opens up per-em tracking/advances
    // relative to default 18pt, display cut (48pt) also diverges from 18pt, and clamped extremes
    // (4pt/6pt, 72pt/96pt) share identical per-em widths.
    let em_w_8 = nr_8.width.get() / 8.0;
    let em_w_18 = nr_18.width.get() / 18.0;
    let em_w_48 = nr_48.width.get() / 48.0;
    assert!(
        em_w_8 > em_w_18 && (em_w_48 - em_w_18).abs() > 1e-2,
        "expected Newsreader opsz to shape distinct per-em widths: 8pt={em_w_8}, 18pt={em_w_18}, 48pt={em_w_48}"
    );
    assert!(
        ((nr_4.width.get() / 4.0) - (nr_6.width.get() / 6.0)).abs() < 1e-4,
        "clamped 4pt and 6pt must share per-em advance"
    );
    assert!(
        ((nr_96.width.get() / 96.0) - (nr_72.width.get() / 72.0)).abs() < 1e-4,
        "clamped 96pt and 72pt must share per-em advance"
    );

    // 2. Combined wght + opsz on italic face sorts ascending by tag (`opsz` before `wght`).
    let nr_bold_italic = shape_serif("Bold Italic", 9.0, 700, true, false);
    assert_eq!(
        nr_bold_italic.lines[0].glyph_runs[0].variations,
        vec![
            FontVariationCoord::from_canonical(*b"opsz", 9.0),
            FontVariationCoord::from_canonical(*b"wght", 700.0),
        ]
    );

    // 3. Superscript binds opsz to its scaled effective font size (`base_size * 0.65`).
    let nr_sup = shape_serif("1", 12.0, 400, false, true);
    let expected_sup_size = 12.0 * crate::text::SUPERSCRIPT_SIZE_SCALE;
    assert_eq!(
        nr_sup.lines[0].glyph_runs[0].font_size,
        pt(expected_sup_size)
    );
    assert_eq!(
        nr_sup.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(
            *b"opsz",
            expected_sup_size
        )]
    );

    // 4. Cross-family fallback applies opsz strictly to resolved faces that declare `opsz`.
    let sans_to_serif = ["Instrument Sans", "Newsreader"];
    let fallback_runs = [ShapingRun {
        text: "A\u{00B1}",
        style: sans_run_style(&sans_to_serif, 10.0),
        run_index: 0,
        link_index: None,
    }];
    let fallback_shaped = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: sans_run_style(&sans_to_serif, 10.0),
            leading: pt(13.0),
            align: TextAlign::Start,
            runs: &fallback_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(fallback_shaped.missing_glyphs.is_empty());
    assert_eq!(fallback_shaped.lines[0].glyph_runs.len(), 2);
    assert!(fallback_shaped.lines[0].glyph_runs[0].variations.is_empty());
    assert_eq!(
        fallback_shaped.lines[0].glyph_runs[1].variations,
        vec![FontVariationCoord::from_canonical(*b"opsz", 10.0)]
    );

    let serif_to_mono = ["Newsreader", "JetBrains Mono"];
    let reverse_runs = [ShapingRun {
        text: "A\u{2192}",
        style: sans_run_style(&serif_to_mono, 10.0),
        run_index: 0,
        link_index: None,
    }];
    let reverse_shaped = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: sans_run_style(&serif_to_mono, 10.0),
            leading: pt(13.0),
            align: TextAlign::Start,
            runs: &reverse_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(reverse_shaped.missing_glyphs.is_empty());
    assert_eq!(reverse_shaped.lines[0].glyph_runs.len(), 2);
    assert_eq!(
        reverse_shaped.lines[0].glyph_runs[0].variations,
        vec![FontVariationCoord::from_canonical(*b"opsz", 10.0)]
    );
    assert!(reverse_shaped.lines[0].glyph_runs[1].variations.is_empty());

    // 5. `MVAR` `cpht` along `opsz` matches `parley` bit-for-bit across default (18pt) and max (72pt).
    let mvar_families = ["Var Opsz MVAR"];
    let mut font_cx = fonts.to_parley_font_context();
    let mut layout_cx: parley::LayoutContext<[u8; 4]> = parley::LayoutContext::new();
    let mut per_em_caps = Vec::new();
    for size_val in [18.0_f32, 45.0, 72.0] {
        let ms = TextMeasureStyle {
            families: &mvar_families,
            size: pt(size_val),
            weight: 400,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: false,
        };
        let cap = shaper.cap_height_pt(&ms);
        assert_eq!(cap, shaper.measure_text("H", &ms).cap_height);
        per_em_caps.push(cap.get() / size_val);

        let opsz = [parley::FontVariation::new(
            parley::setting::Tag::new(b"opsz"),
            size_val,
        )];
        let mut builder = layout_cx.ranged_builder(&mut font_cx, "H", 1.0, false);
        builder.push_default(parley::StyleProperty::FontFamily(
            parley::FontFamily::Single(parley::FontFamilyName::named("Var Opsz MVAR")),
        ));
        builder.push_default(parley::StyleProperty::FontSize(size_val));
        builder.push_default(parley::StyleProperty::FontVariations(
            parley::FontVariations::from(&opsz),
        ));
        let mut layout: parley::Layout<[u8; 4]> = builder.build("H");
        layout.break_all_lines(None);
        let parley_cap = layout
            .lines()
            .next()
            .unwrap()
            .runs()
            .next()
            .unwrap()
            .font_metrics()
            .cap_height
            .unwrap();
        assert_eq!(
            cap.get().to_bits(),
            parley_cap.to_bits(),
            "opsz MVAR cap_height diverged from parley at {size_val}pt"
        );
    }
    assert!(
        per_em_caps[0] < per_em_caps[1] && per_em_caps[1] < per_em_caps[2],
        "expected MVAR cpht/em to increase across opsz 18 -> 45 -> 72: {per_em_caps:?}"
    );
}

#[test]
fn physical_align_half_leading_and_shaped_paragraph_metadata() {
    use crate::text::{PhysicalTextAlign, ShapedParagraph, half_leading, resolve_physical_align};

    assert_eq!(
        resolve_physical_align(TextAlign::Start, false),
        PhysicalTextAlign::Left
    );
    assert_eq!(
        resolve_physical_align(TextAlign::Center, false),
        PhysicalTextAlign::Center
    );
    assert_eq!(
        resolve_physical_align(TextAlign::End, false),
        PhysicalTextAlign::Right
    );
    assert_eq!(
        resolve_physical_align(TextAlign::Start, true),
        PhysicalTextAlign::Right
    );
    assert_eq!(
        resolve_physical_align(TextAlign::Center, true),
        PhysicalTextAlign::Center
    );
    assert_eq!(
        resolve_physical_align(TextAlign::End, true),
        PhysicalTextAlign::Left
    );

    assert_eq!(half_leading(16.0, 8.0, 2.0), 3.0);
    assert_eq!(half_leading(8.0, 8.0, 2.0), -1.0);

    let empty = ShapedParagraph::empty();
    assert!(empty.text.is_empty());
    assert!(!empty.is_rtl);
    assert_eq!(empty.top_half_leading, Pt::ZERO);

    let mut fonts = FontSet::new();
    fonts.register(DEFAULT_LATIN_FONTS[0].bytes).unwrap();
    fonts.register(build_synthetic_arabic_font()).unwrap();
    let shaper = TextShaper::new(&fonts);

    // Generous leading produces positive `top_half_leading`; tight leading clamps to 0.
    let latin_families = ["Instrument Sans"];
    let latin_style = sans_run_style(&latin_families, 10.0);
    let latin_runs = [ShapingRun {
        text: "Hello",
        style: latin_style,
        run_index: 0,
        link_index: None,
    }];
    let generous = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: latin_style,
            leading: pt(24.0),
            align: TextAlign::Start,
            runs: &latin_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(!generous.is_rtl);
    assert!(generous.top_half_leading.get() > 4.0);

    let tight = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: latin_style,
            leading: pt(8.0),
            align: TextAlign::Start,
            runs: &latin_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(!tight.is_rtl);
    assert_eq!(tight.top_half_leading, Pt::ZERO);

    // RTL Arabic sets `is_rtl == true`.
    let arabic_families = ["Test Arabic"];
    let arabic_style = sans_run_style(&arabic_families, 10.0);
    let arabic_runs = [ShapingRun {
        text: "\u{0627}\u{0628}\u{062A}",
        style: arabic_style,
        run_index: 0,
        link_index: None,
    }];
    let rtl = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: arabic_style,
            leading: pt(14.0),
            align: TextAlign::Start,
            runs: &arabic_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(rtl.is_rtl);
}

#[test]
fn measure_and_shape_text_matches_measure_text_and_exposes_rtl_and_glyph_runs() {
    let mut fonts = default_latin_font_set();
    fonts.register(build_synthetic_arabic_font()).unwrap();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let shaper = TextShaper::new(&fonts);

    // Non-empty Latin: single pass matches `measure_text` exactly and populates glyph runs.
    let latin_families = ["Instrument Sans"];
    let latin_style = measure_style(&latin_families, 10.0);
    let (measured, shaped) = shaper.measure_and_shape_text("Revenue 123", &latin_style);
    let via_trait = shaper.measure_text("Revenue 123", &latin_style);
    assert_eq!(measured, via_trait);
    assert_eq!(shaped.text, "Revenue 123");
    assert_eq!(shaped.width, measured.width);
    assert!(!shaped.is_rtl);
    assert_eq!(shaped.lines.len(), 1);
    assert!(!shaped.lines[0].glyph_runs.is_empty());
    assert_eq!(shaped.lines[0].glyph_runs[0].run_index, 0);

    // RTL Arabic sets `is_rtl == true` and resolves Test Arabic face.
    let rtl_families = ["Instrument Sans", "Test Arabic"];
    let rtl_style = measure_style(&rtl_families, 10.0);
    let (rtl_measured, rtl_shaped) =
        shaper.measure_and_shape_text("\u{0627}\u{0628}\u{062A}", &rtl_style);
    assert_eq!(
        rtl_measured,
        shaper.measure_text("\u{0627}\u{0628}\u{062A}", &rtl_style)
    );
    assert!(rtl_shaped.is_rtl);
    assert!(rtl_measured.missing_glyphs.is_empty());

    // Empty text returns positive font metrics + empty ShapedParagraph.
    let (empty_m, empty_s) = shaper.measure_and_shape_text("", &latin_style);
    assert_eq!(empty_m, shaper.measure_text("", &latin_style));
    assert_eq!(empty_m.width, Pt::ZERO);
    assert!(empty_m.ascent.is_positive());
    assert!(empty_s.lines.is_empty());
    assert!(!empty_s.is_rtl);

    // Zero size returns zeroed metrics + preserves missing glyphs on both outputs.
    let zero_style = measure_style(&latin_families, 0.0);
    let (zero_m, zero_s) = shaper.measure_and_shape_text("\u{4E2D}", &zero_style);
    assert_eq!(zero_m, shaper.measure_text("\u{4E2D}", &zero_style));
    assert_eq!(zero_m.width, Pt::ZERO);
    assert_eq!(zero_m.ascent, Pt::ZERO);
    assert_eq!(zero_m.cap_height, Pt::ZERO);
    assert_eq!(zero_m.missing_glyphs.len(), 1);
    assert_eq!(zero_s.missing_glyphs, zero_m.missing_glyphs);
}

#[test]
fn measure_text_fast_path_exact_parity_with_measure_and_shape_text() {
    let mut fonts = default_latin_font_set();
    fonts.register(build_synthetic_arabic_font()).unwrap();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let shaper = TextShaper::new(&fonts);

    let latin = ["Instrument Sans"];
    let serif = ["Newsreader"];
    let rtl_stack = ["Instrument Sans", "Test Arabic"];
    let unmatched = ["NoSuchFontFamily"];

    let latin_regular = measure_style(&latin, 10.0);
    let latin_bold_italic_spaced = TextMeasureStyle {
        families: &latin,
        size: pt(12.0),
        weight: 700,
        italic: true,
        letter_spacing: pt(1.25),
        tnum: true,
    };
    let serif_regular = measure_style(&serif, 11.0);
    let rtl_style = measure_style(&rtl_stack, 10.0);
    let unmatched_style = measure_style(&unmatched, 10.0);
    let zero_latin = measure_style(&latin, 0.0);
    let zero_unmatched = measure_style(&unmatched, 0.0);

    // 1. Ligatures: verify bundled font genuinely forms ligatures and fast path matches exactly.
    for (text, style) in [
        ("fi fl", &latin_regular),
        ("office", &latin_regular),
        ("fi fl office", &serif_regular),
        ("fi 123.45", &latin_bold_italic_spaced),
    ] {
        let (expected, shaped) = shaper.measure_and_shape_text(text, style);
        let actual = shaper.measure_text(text, style);
        assert_eq!(actual, expected, "ligature parity mismatch for {text:?}");
        assert!(actual.missing_glyphs.is_empty());
        assert!(actual.width.is_positive());
        if text == "fi fl" || text == "office" {
            let glyph_count: usize = shaped
                .lines
                .iter()
                .flat_map(|l| l.glyph_runs.iter())
                .map(|r| r.glyphs.len())
                .sum();
            assert!(
                glyph_count < text.chars().count(),
                "expected ligature glyph reduction for {text:?}, got {glyph_count} glyphs"
            );
        }
    }

    // 2. Multiline strings (plain, trailing newline, and mixed missing glyphs across lines).
    for (text, style, expected_missing) in [
        ("alpha\nbeta gamma", &latin_regular, 0usize),
        ("alpha\n", &latin_regular, 0usize),
        ("alpha\u{4E2D}\nbeta\u{6587} gamma", &latin_regular, 2usize),
    ] {
        let (expected, shaped) = shaper.measure_and_shape_text(text, style);
        let actual = shaper.measure_text(text, style);
        assert_eq!(actual, expected, "multiline parity mismatch for {text:?}");
        assert_eq!(shaped.lines.len(), 2, "expected 2 lines for {text:?}");
        assert_eq!(actual.missing_glyphs.len(), expected_missing);
    }

    // 3. RTL Arabic (plain, mixed RTL + missing glyphs verifying logical-order sort, multiline RTL).
    for (text, expected_missing) in [
        ("\u{0627}\u{0628}\u{062A}", 0usize),
        ("\u{0627}\u{4E2D}\u{0628}\u{6587}\u{062A}", 2usize),
        ("\u{0627}\u{0628}\n\u{062A}\u{4E2D}", 1usize),
    ] {
        let (expected, shaped) = shaper.measure_and_shape_text(text, &rtl_style);
        let actual = shaper.measure_text(text, &rtl_style);
        assert_eq!(actual, expected, "RTL parity mismatch for {text:?}");
        assert!(shaped.is_rtl);
        assert_eq!(actual.missing_glyphs.len(), expected_missing);
    }

    // 4. Missing glyphs (present + missing, ligature + missing, unmatched font stack, multiline unmatched).
    for (text, style, expected_missing) in [
        ("USD \u{4E2D}\u{6587} 100", &latin_regular, 2usize),
        ("fi\u{4E2D}fl", &latin_regular, 1usize),
        ("Hello", &unmatched_style, 5usize),
        ("line1\nline2", &unmatched_style, 10usize),
    ] {
        let (expected, _) = shaper.measure_and_shape_text(text, style);
        let actual = shaper.measure_text(text, style);
        assert_eq!(
            actual, expected,
            "missing glyph parity mismatch for {text:?}"
        );
        assert_eq!(actual.missing_glyphs.len(), expected_missing);
    }

    // 5. Empty string (positive size, zero size, unmatched stack).
    for style in [
        &latin_regular,
        &zero_latin,
        &unmatched_style,
        &zero_unmatched,
    ] {
        let (expected, shaped) = shaper.measure_and_shape_text("", style);
        let actual = shaper.measure_text("", style);
        assert_eq!(
            actual, expected,
            "empty string parity mismatch for {style:?}"
        );
        assert_eq!(actual.width, Pt::ZERO);
        assert!(actual.missing_glyphs.is_empty());
        assert!(shaped.lines.is_empty());
    }

    // 6. Zero size with non-empty text (present glyphs, missing glyphs, multiline missing, unmatched).
    for (text, style, expected_missing) in [
        ("Hello", &zero_latin, 0usize),
        ("\u{4E2D}", &zero_latin, 1usize),
        ("A\u{4E2D}\nB\u{6587}", &zero_latin, 2usize),
        ("Hi\n!", &zero_unmatched, 3usize),
    ] {
        let (expected, _) = shaper.measure_and_shape_text(text, style);
        let actual = shaper.measure_text(text, style);
        assert_eq!(actual, expected, "zero-size parity mismatch for {text:?}");
        assert_eq!(actual.width, Pt::ZERO);
        assert_eq!(actual.ascent, Pt::ZERO);
        assert_eq!(actual.descent, Pt::ZERO);
        assert_eq!(actual.cap_height, Pt::ZERO);
        assert_eq!(actual.missing_glyphs.len(), expected_missing);
    }
}

#[test]
fn wrap_text_latin_kerning_whitespace_cjk_rtl_missing_glyphs_and_edge_cases() {
    let mut fonts = default_latin_font_set();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    fonts.register(build_synthetic_arabic_font()).unwrap();
    let shaper = TextShaper::new(&fonts);

    let sans = ["Instrument Sans"];
    let cjk_stack = ["Instrument Sans", "Test CJK"];
    let rtl_stack = ["Instrument Sans", "Test Arabic"];
    let unmatched = ["NoSuchFontFamily"];

    let name_style = TextMeasureStyle {
        families: &sans,
        size: pt(8.5),
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let tearsheet_style = TextMeasureStyle {
        size: pt(7.0),
        ..name_style
    };
    let spaced_style = TextMeasureStyle {
        letter_spacing: pt(1.5),
        ..name_style
    };
    let cjk_style = measure_style(&cjk_stack, 8.5);
    let rtl_style = measure_style(&rtl_stack, 8.5);
    let unmatched_style = measure_style(&unmatched, 8.5);
    let zero_style = measure_style(&sans, 0.0);

    let assert_standalone_parity = |wrapped: &WrappedText, style: &TextMeasureStyle<'_>| {
        for line in &wrapped.lines {
            let standalone = shaper.measure_text(&line.text, style);
            assert_eq!(
                line.width, standalone.width,
                "wrapped line {:?} width must match standalone measure_text bit-for-bit",
                line.text
            );
            assert_eq!(line.ascent, standalone.ascent);
            assert_eq!(line.descent, standalone.descent);
            assert_eq!(line.cap_height, standalone.cap_height);
        }
    };

    // 1. Latin multi-word wrapping, hyphens, and unbreakable tokens.
    let freight = shaper.wrap_text("Freight Rail", &name_style, pt(40.0));
    let freight_texts: Vec<&str> = freight.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(freight_texts, vec!["Freight", "Rail"]);
    assert!(freight.missing_glyphs.is_empty());
    assert_standalone_parity(&freight, &name_style);

    let aero = shaper.wrap_text("Aerospace & Defense Systems", &name_style, pt(55.0));
    let aero_texts: Vec<&str> = aero.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(aero_texts, vec!["Aerospace &", "Defense", "Systems"]);
    assert_standalone_parity(&aero, &name_style);

    let hyphen = shaper.wrap_text("Mid-Market Equity", &name_style, pt(45.0));
    let hyphen_texts: Vec<&str> = hyphen.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(hyphen_texts, vec!["Mid-", "Market", "Equity"]);
    assert_standalone_parity(&hyphen, &name_style);

    let unbreakable = shaper.wrap_text("Supercalifragilistic", &name_style, pt(40.0));
    assert_eq!(unbreakable.lines.len(), 1);
    assert_eq!(unbreakable.lines[0].text, "Supercalifragilistic");
    assert!(unbreakable.lines[0].width > pt(40.0));
    assert_standalone_parity(&unbreakable, &name_style);

    // 2. Cross-break kerning parity ("Tax/WC" loses '/'-'W' negative kerning once split).
    let tax_wc = shaper.wrap_text("Tax/WC", &tearsheet_style, pt(20.0));
    let tax_texts: Vec<&str> = tax_wc.lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(tax_texts, vec!["Tax/", "WC"]);
    assert_standalone_parity(&tax_wc, &tearsheet_style);

    // 3. Whitespace edge cases: multiple break spaces, NBSP, trailing spaces, leading spaces, explicit newlines, letter_spacing.
    let double_sp = shaper.wrap_text("Freight  Rail", &name_style, pt(40.0));
    assert_eq!(
        double_sp
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["Freight", "Rail"]
    );
    assert_standalone_parity(&double_sp, &name_style);

    let nbsp = shaper.wrap_text("Freight\u{00A0}Rail", &name_style, pt(40.0));
    assert_eq!(nbsp.lines.len(), 1);
    assert_eq!(nbsp.lines[0].text, "Freight\u{00A0}Rail");
    assert_standalone_parity(&nbsp, &name_style);

    let nbsp_then_sp = shaper.wrap_text("Freight\u{00A0} Rail", &name_style, pt(40.0));
    assert_eq!(
        nbsp_then_sp
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["Freight\u{00A0}", "Rail"]
    );
    assert_standalone_parity(&nbsp_then_sp, &name_style);

    let trailing_fit = shaper.wrap_text("Freight   ", &name_style, pt(100.0));
    assert_eq!(trailing_fit.lines.len(), 1);
    assert_eq!(trailing_fit.lines[0].text, "Freight   ");
    assert_standalone_parity(&trailing_fit, &name_style);

    let w_freight = shaper.measure_text("Freight", &name_style).width;
    let trailing_hang = shaper.wrap_text("Freight   ", &name_style, pt(w_freight.get() + 0.5));
    assert_eq!(trailing_hang.lines.len(), 1);
    assert_eq!(trailing_hang.lines[0].text, "Freight   ");
    assert_standalone_parity(&trailing_hang, &name_style);

    let leading_sp = shaper.wrap_text("   Freight", &name_style, pt(10.0));
    assert_eq!(
        leading_sp
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["", "Freight"]
    );
    assert_eq!(leading_sp.lines[0].width, Pt::ZERO);
    assert_standalone_parity(&leading_sp, &name_style);

    for explicit in ["A\nB", "A\r\nB", "A\u{2028}B", "A\u{2029}B"] {
        let wrapped = shaper.wrap_text(explicit, &name_style, pt(100.0));
        assert_eq!(
            wrapped
                .lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>(),
            vec!["A", "B"],
            "explicit break in {explicit:?} must be trimmed"
        );
        assert_standalone_parity(&wrapped, &name_style);
    }

    for trailing in ["A\n", "A\u{2028}", "A\u{2029}"] {
        let wrapped = shaper.wrap_text(trailing, &name_style, pt(100.0));
        assert_eq!(
            wrapped
                .lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>(),
            vec!["A", ""],
            "trailing explicit break in {trailing:?} must be trimmed"
        );
        assert_standalone_parity(&wrapped, &name_style);
    }

    let spaced = shaper.wrap_text("Freight Rail", &spaced_style, pt(45.0));
    assert_eq!(
        spaced
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["Freight", "Rail"]
    );
    assert_standalone_parity(&spaced, &spaced_style);

    // 4. CJK and Arabic RTL wrapping + standalone parity.
    let cjk_full = shaper.measure_text("\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}", &cjk_style);
    assert!(cjk_full.missing_glyphs.is_empty());
    let cjk_wrapped = shaper.wrap_text(
        "\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}",
        &cjk_style,
        pt(cjk_full.width.get() * 0.55),
    );
    assert!(
        cjk_wrapped.lines.len() >= 2,
        "expected CJK text to wrap, got {:?}",
        cjk_wrapped.lines
    );
    assert!(cjk_wrapped.missing_glyphs.is_empty());
    assert_standalone_parity(&cjk_wrapped, &cjk_style);

    let rtl_input = "\u{0627}\u{0628} \u{062A}\u{0627} \u{0628}\u{062A}";
    let rtl_full = shaper.measure_text(rtl_input, &rtl_style);
    assert!(rtl_full.missing_glyphs.is_empty());
    let rtl_wrapped = shaper.wrap_text(rtl_input, &rtl_style, pt(rtl_full.width.get() * 0.45));
    assert!(
        rtl_wrapped.lines.len() >= 2,
        "expected Arabic RTL text to wrap, got {:?}",
        rtl_wrapped.lines
    );
    assert!(rtl_wrapped.missing_glyphs.is_empty());
    assert_standalone_parity(&rtl_wrapped, &rtl_style);

    // 5. Missing glyphs preserve original byte offsets across wrapped lines.
    let mixed = "USD \u{4E2D} Rail \u{6587}";
    let expected_mg = shaper.measure_text(mixed, &name_style).missing_glyphs;
    let wrapped_mg = shaper.wrap_text(mixed, &name_style, pt(30.0));
    assert!(wrapped_mg.lines.len() >= 2);
    assert_eq!(wrapped_mg.missing_glyphs, expected_mg);
    assert_standalone_parity(&wrapped_mg, &name_style);

    // 6. Degenerate cases: empty, zero/negative max_width, zero size, unmatched stack, determinism.
    for style in [&name_style, &zero_style, &unmatched_style] {
        let empty = shaper.wrap_text("", style, pt(40.0));
        assert!(empty.lines.is_empty());
        assert!(empty.missing_glyphs.is_empty());
    }

    let zero_max = shaper.wrap_text("Freight Rail", &name_style, Pt::ZERO);
    let neg_max = shaper.wrap_text("Freight Rail", &name_style, pt(-5.0));
    assert_eq!(zero_max, neg_max);
    assert_eq!(
        zero_max
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        vec!["Freight", "Rail"]
    );

    let zero_sz = shaper.wrap_text("Hi \u{4E2D}", &zero_style, pt(10.0));
    assert_eq!(
        zero_sz.lines,
        vec![WrappedLine {
            text: "Hi \u{4E2D}".to_owned(),
            width: Pt::ZERO,
            ascent: Pt::ZERO,
            descent: Pt::ZERO,
            cap_height: Pt::ZERO,
        }]
    );
    assert_eq!(
        zero_sz.missing_glyphs,
        shaper
            .measure_text("Hi \u{4E2D}", &zero_style)
            .missing_glyphs
    );

    let unm = shaper.wrap_text("Freight Rail", &unmatched_style, pt(10.0));
    assert_eq!(unm.lines.len(), 1);
    assert_eq!(unm.lines[0].width, Pt::ZERO);
    assert_eq!(
        unm.missing_glyphs,
        shaper
            .measure_text("Freight Rail", &unmatched_style)
            .missing_glyphs
    );

    // Determinism across repeated/interleaved calls on the same TextShaper.
    let freight_again = shaper.wrap_text("Freight Rail", &name_style, pt(40.0));
    assert_eq!(freight, freight_again);
}

#[test]
fn shaped_glyph_run_is_rtl_tracks_ltr_rtl_and_mixed_bidi_runs() {
    let mut fonts = default_latin_font_set();
    fonts.register(build_synthetic_arabic_font()).unwrap();
    let shaper = TextShaper::new(&fonts);
    let families = ["Instrument Sans", "Test Arabic"];
    let style = sans_run_style(&families, 12.0);

    let (ltr_runs, base, leading, align) =
        single_run_spec("Revenue Q4", style, 16.0, TextAlign::Start);
    let ltr = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: base,
            leading,
            align,
            runs: &ltr_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(!ltr.is_rtl);
    assert!(!ltr.lines[0].glyph_runs.is_empty());
    assert!(ltr.lines[0].glyph_runs.iter().all(|run| !run.is_rtl));

    let (rtl_runs, base, leading, align) =
        single_run_spec("\u{0627}\u{0628}\u{062A}", style, 16.0, TextAlign::Start);
    let rtl = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: base,
            leading,
            align,
            runs: &rtl_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(rtl.is_rtl);
    assert!(!rtl.lines[0].glyph_runs.is_empty());
    assert!(rtl.lines[0].glyph_runs.iter().all(|run| run.is_rtl));

    let (bidi_runs, base, leading, align) = single_run_spec(
        "Order \u{0627}\u{0628}\u{062A} 2026",
        style,
        16.0,
        TextAlign::Start,
    );
    let bidi = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: base,
            leading,
            align,
            runs: &bidi_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(!bidi.is_rtl);
    let runs = &bidi.lines[0].glyph_runs;
    assert!(
        runs.iter().any(|run| !run.is_rtl),
        "mixed BiDi paragraph must contain at least one LTR run"
    );
    assert!(
        runs.iter().any(|run| run.is_rtl),
        "mixed BiDi paragraph must contain at least one RTL run"
    );
}

#[test]
fn extract_span_rects_handles_wrapping_styling_whitespace_ligatures_bidi_and_empty() {
    let mut fonts = default_latin_font_set();
    fonts.register(build_synthetic_arabic_font()).unwrap();
    let shaper = TextShaper::new(&fonts);
    let sans = ["Instrument Sans"];
    let regular = sans_run_style(&sans, 12.0);
    let mut bold = regular;
    bold.weight = 700;
    let mut italic = regular;
    italic.italic = true;
    let origin = Point {
        x: pt(20.0),
        y: pt(30.0),
    };

    // 1. Styled nested runs (`strong` + `emph`) merge into one tight typographic rect per line,
    //    and wrapping across 2 lines emits 2 line rects with zero overhanging trailing whitespace.
    let runs = [
        ShapingRun {
            text: "Lead ",
            style: regular,
            run_index: 0,
            link_index: None,
        },
        ShapingRun {
            text: "alpha ",
            style: bold,
            run_index: 1,
            link_index: None,
        },
        ShapingRun {
            text: "beta ",
            style: italic,
            run_index: 2,
            link_index: None,
        },
        ShapingRun {
            text: "gamma",
            style: regular,
            run_index: 3,
            link_index: None,
        },
    ];
    let spec = ParagraphSpec {
        base_style: regular,
        leading: pt(18.0),
        align: TextAlign::Start,
        runs: &runs,
    };
    let single = shaper.shape_paragraph(&spec, TextWidthConstraint::Unbounded);
    let span_start = "Lead ".len();
    let span_end = single.text.len();
    let single_rects = extract_span_rects(&single, origin, span_start, span_end);
    assert_eq!(single_rects.len(), 1);
    let r0 = single_rects[0];
    let run0 = &single.lines[0].glyph_runs[1];
    assert!(
        (r0.y().get() - (origin.y.get() + run0.baseline_y.get() - run0.ascent.get())).abs() < 0.05,
        "span rect top must match typographic baseline_y - ascent"
    );
    assert!(
        (r0.height().get() - (run0.ascent.get() + run0.descent.get())).abs() < 0.05,
        "span rect height must match typographic ascent + descent (tighter than leading=18)"
    );
    assert!(r0.height().get() < 18.0);

    // Force wrap right after "Lead alpha " so line 0 ends with hanging space inside the span.
    let wrap_w = pt(single.width.get() * 0.52);
    let wrapped = shaper.shape_paragraph(&spec, TextWidthConstraint::Tight(wrap_w));
    assert!(
        wrapped.lines.len() >= 2,
        "expected wrapped paragraph >= 2 lines, got {}",
        wrapped.lines.len()
    );
    let wrapped_rects = extract_span_rects(&wrapped, origin, span_start, span_end);
    assert_eq!(wrapped_rects.len(), wrapped.lines.len());
    for (idx, (rect, line)) in wrapped_rects.iter().zip(&wrapped.lines).enumerate() {
        let vis_end = origin.x.get() + line.offset_x.get() + line.visible_advance.get();
        assert!(
            rect.x().get() + rect.width().get() <= vis_end + 1e-3,
            "line {idx} span rect must clamp to visible_advance (no overhanging trailing space)"
        );
    }

    // Trailing-space-only span at end of wrapped line 0 yields empty rects.
    let trailing_space_start = "Lead alpha".len();
    let trailing_space_end = "Lead alpha ".len();
    assert!(
        extract_span_rects(&wrapped, origin, trailing_space_start, trailing_space_end).is_empty(),
        "whitespace-only span must return empty rects"
    );
    assert!(extract_span_rects(&wrapped, origin, span_start, span_start).is_empty());

    // 2. Cross-boundary ligature: "of" + "fice" where "ffi" glyph covers bytes 1..4;
    //    span covering "fice" (2..6) overlaps 1..4 so the ligature glyph is included.
    let (office_runs, base, leading, align) =
        single_run_spec("office", regular, 16.0, TextAlign::Start);
    let office = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: base,
            leading,
            align,
            runs: &office_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    let full_office_rects = extract_span_rects(&office, origin, 0, 6);
    let fice_rects = extract_span_rects(&office, origin, 2, 6);
    let ce_rects = extract_span_rects(&office, origin, 4, 6);
    assert_eq!(full_office_rects.len(), 1);
    assert_eq!(fice_rects.len(), 1);
    assert_eq!(ce_rects.len(), 1);
    assert!(
        fice_rects[0].x() < ce_rects[0].x() && fice_rects[0].width() > ce_rects[0].width(),
        "cross-boundary ligature range 2..6 must include the 'ffi' ligature glyph (1..4)"
    );
    let o_adv = office.lines[0].glyph_runs[0].glyphs[0].x_advance.get();
    assert!(
        (fice_rects[0].x().get() - (origin.x.get() + o_adv)).abs() < 0.05,
        "fice span must start at the 'ffi' ligature left edge"
    );

    // 3. BiDi-split visual fragments: logical span covering Arabic + Latin + Arabic produces
    //    disjoint visual fragments when an un-spanned run intervenes visually.
    let bidi_families = ["Instrument Sans", "Test Arabic"];
    let bidi_style = sans_run_style(&bidi_families, 12.0);
    // In RTL base paragraph: logical "\u{0627}\u{0628} ABC \u{062A}\u{062B}" lays out visually as
    // [second Arabic] [ABC (LTR)] [first Arabic].
    // A logical span starting inside the first Arabic word and ending at "A" (bytes spanning
    // first Arabic + " A") splits across the visually-intervening "BC " when we highlight
    // logical "\u{0627}\u{0628} A" vs "BC":
    // Visually from left to right: [\u{062B}\u{062A}] ["A"]["B"]["C"] [\u{0628}\u{0627}].
    // So logical "\u{0627}\u{0628} A" has visual fragments ["A"] and [\u{0628}\u{0627}] separated by "BC"!
    let bidi_text = "\u{0627}\u{0628} ABC \u{062A}\u{062B}";
    let (bidi_runs, base, leading, align) =
        single_run_spec(bidi_text, bidi_style, 16.0, TextAlign::Start);
    let bidi = shaper.shape_paragraph(
        &ParagraphSpec {
            base_style: base,
            leading,
            align,
            runs: &bidi_runs,
        },
        TextWidthConstraint::Unbounded,
    );
    assert!(bidi.is_rtl);
    let split_end = "\u{0627}\u{0628} A".len();
    let bidi_rects = extract_span_rects(&bidi, origin, 0, split_end);
    assert_eq!(
        bidi_rects.len(),
        2,
        "BiDi-split logical span must emit 2 disjoint visual fragments, got {bidi_rects:?}"
    );
    assert!(
        bidi_rects[0].x().get() + bidi_rects[0].width().get() < bidi_rects[1].x().get(),
        "BiDi visual fragments must be strictly disjoint horizontally: {bidi_rects:?}"
    );
}

#[test]
fn owned_text_shaper_is_send_sync_static_and_matches_text_shaper_bit_for_bit() {
    fn assert_send_sync_static<T: Send + Sync + 'static>() {}
    assert_send_sync_static::<crate::text::OwnedTextShaper>();

    let fonts = default_latin_font_set();
    let borrowed = TextShaper::new(&fonts);
    let mut owned = crate::text::OwnedTextShaper::new(&fonts);
    let families = ["Instrument Sans"];

    let cases: &[(&str, f32, u16, bool, bool)] = &[
        ("$150M", 8.0, 400, false, false),
        ("$150M", 8.0, 700, false, true),
        ("+$10.5M (37.5%)", 9.5, 500, true, true),
        ("1,240", 7.0, 600, false, false),
        ("Alpha\n$200M", 8.5, 500, false, false),
        ("", 8.0, 400, false, false),
    ];

    for &(text, size_pt, weight, italic, tnum) in cases {
        let mut style = sans_run_style(&families, size_pt);
        style.weight = weight;
        style.italic = italic;
        style.tnum = tnum;
        let (runs, base_style, leading, align) =
            single_run_spec(text, style, size_pt * 1.2, TextAlign::Start);
        let spec = ParagraphSpec {
            base_style,
            leading,
            align,
            runs: &runs,
        };
        let expected = borrowed.shape_paragraph(&spec, TextWidthConstraint::Unbounded);
        let actual = owned.shape_paragraph(&fonts, &spec, TextWidthConstraint::Unbounded);
        assert_eq!(
            actual, expected,
            "OwnedTextShaper must match TextShaper bit-for-bit for {text:?} ({size_pt}pt, w{weight}, italic={italic}, tnum={tnum})"
        );
    }

    // Missing-glyph parity on a synthetic subset font lacking `'5'`.
    let (version, mut tables) = read_sfnt_tables(DEFAULT_LATIN_FONTS[0].bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Subset Sans", "Regular", "SubsetSans-Regular"),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[
            (u16::from(b'$'), 4),
            (u16::from(b'0'), 5),
            (u16::from(b'1'), 6),
        ]),
    ));
    let subset_bytes = build_sfnt(version, tables);
    let mut subset_fonts = FontSet::new();
    subset_fonts.register(subset_bytes).unwrap();
    let borrowed_sub = TextShaper::new(&subset_fonts);
    let mut owned_sub = crate::text::OwnedTextShaper::new(&subset_fonts);
    let sub_families = ["Subset Sans"];
    let sub_style = sans_run_style(&sub_families, 8.0);
    let (runs, base_style, leading, align) =
        single_run_spec("$150", sub_style, 10.0, TextAlign::Start);
    let spec = ParagraphSpec {
        base_style,
        leading,
        align,
        runs: &runs,
    };
    let expected = borrowed_sub.shape_paragraph(&spec, TextWidthConstraint::Unbounded);
    let actual = owned_sub.shape_paragraph(&subset_fonts, &spec, TextWidthConstraint::Unbounded);
    assert!(!expected.missing_glyphs.is_empty());
    assert_eq!(actual, expected);
}
