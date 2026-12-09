//! Bundled default Latin fonts for `f10` (SIL OFL 1.1).
//!
//! Pure zero-dependency crate exposing unmodified upstream variable font byte slices via
//! `include_bytes!`.
//!
//! Provenance:
//! - `Instrument Sans` (2 variable `.ttf` faces; `wdth` `75..=100`, `wght` `400..=700`):
//!   `google/fonts@830874326c27` `ofl/instrumentsans` (`OFL-InstrumentSans.txt`, no Reserved Font
//!   Name).
//! - `JetBrains Mono` (2 variable `.ttf` faces; `wght` `100..=800`):
//!   `google/fonts@5b2a790a0441` `ofl/jetbrainsmono` (`OFL-JetBrainsMono.txt`, no Reserved Font
//!   Name).
//! - `Newsreader` (2 variable `.ttf` faces; `wght` `200..=800`, `opsz` `6..=72`):
//!   `google/fonts@8f0bd9221b93` `ofl/newsreader` (`OFL-Newsreader.txt`, no Reserved Font Name).

/// A bundled font face with its source filename, family name, and raw bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundledFont {
    pub file_name: &'static str,
    pub family: &'static str,
    pub bytes: &'static [u8],
}

/// 6 variable OFL-1.1 Latin faces (~1,682 KiB total):
/// - Instrument Sans: Variable (`wdth`, `wght`), Italic Variable (`wdth`, `wght`)
/// - JetBrains Mono: Variable (`wght`), Italic Variable (`wght`)
/// - Newsreader: Variable (`wght`, `opsz`), Italic Variable (`wght`, `opsz`)
pub const DEFAULT_LATIN_FONTS: &[BundledFont] = &[
    BundledFont {
        file_name: "InstrumentSans-Variable.ttf",
        family: "Instrument Sans",
        bytes: include_bytes!("../fonts/InstrumentSans-Variable.ttf"),
    },
    BundledFont {
        file_name: "InstrumentSans-Italic-Variable.ttf",
        family: "Instrument Sans",
        bytes: include_bytes!("../fonts/InstrumentSans-Italic-Variable.ttf"),
    },
    BundledFont {
        file_name: "JetBrainsMono-Variable.ttf",
        family: "JetBrains Mono",
        bytes: include_bytes!("../fonts/JetBrainsMono-Variable.ttf"),
    },
    BundledFont {
        file_name: "JetBrainsMono-Italic-Variable.ttf",
        family: "JetBrains Mono",
        bytes: include_bytes!("../fonts/JetBrainsMono-Italic-Variable.ttf"),
    },
    BundledFont {
        file_name: "Newsreader-Variable.ttf",
        family: "Newsreader",
        bytes: include_bytes!("../fonts/Newsreader-Variable.ttf"),
    },
    BundledFont {
        file_name: "Newsreader-Italic-Variable.ttf",
        family: "Newsreader",
        bytes: include_bytes!("../fonts/Newsreader-Italic-Variable.ttf"),
    },
];

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::DEFAULT_LATIN_FONTS;

    const SFNT_TRUETYPE_VERSION: [u8; 4] = [0x00, 0x01, 0x00, 0x00];
    const SFNT_HEADER_LEN: usize = 12;
    const TABLE_RECORD_LEN: usize = 16;
    const HEAD_CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;
    const MAX_BUNDLE_BYTES: usize = 1750 * 1024;

    struct TableRecord {
        checksum: u32,
        offset: usize,
        length: usize,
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

    fn read_tables(bytes: &[u8]) -> BTreeMap<[u8; 4], TableRecord> {
        assert!(
            bytes.len() >= SFNT_HEADER_LEN,
            "font data shorter than SFNT header"
        );
        let version: [u8; 4] = bytes[0..4].try_into().unwrap();
        assert_eq!(
            version, SFNT_TRUETYPE_VERSION,
            "expected TrueType SFNT version header"
        );

        let num_tables = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
        assert!(num_tables > 0, "font has zero SFNT tables");
        let dir_end = SFNT_HEADER_LEN + num_tables * TABLE_RECORD_LEN;
        assert!(
            bytes.len() >= dir_end,
            "font truncated before end of SFNT table directory"
        );

        let mut tables = BTreeMap::new();
        for index in 0..num_tables {
            let start = SFNT_HEADER_LEN + index * TABLE_RECORD_LEN;
            let tag: [u8; 4] = bytes[start..start + 4].try_into().unwrap();
            let checksum = u32::from_be_bytes(bytes[start + 4..start + 8].try_into().unwrap());
            let offset = usize::try_from(u32::from_be_bytes(
                bytes[start + 8..start + 12].try_into().unwrap(),
            ))
            .unwrap();
            let length = usize::try_from(u32::from_be_bytes(
                bytes[start + 12..start + 16].try_into().unwrap(),
            ))
            .unwrap();
            assert!(
                offset
                    .checked_add(length)
                    .is_some_and(|end| end <= bytes.len()),
                "table {:?} out of bounds",
                core::str::from_utf8(&tag)
            );
            let prev = tables.insert(
                tag,
                TableRecord {
                    checksum,
                    offset,
                    length,
                },
            );
            assert!(prev.is_none(), "duplicate SFNT table tag");
        }
        tables
    }

    #[test]
    fn bundled_fonts_count_and_metadata() {
        assert_eq!(DEFAULT_LATIN_FONTS.len(), 6);

        let file_names: BTreeSet<&str> = DEFAULT_LATIN_FONTS
            .iter()
            .map(|font| font.file_name)
            .collect();
        assert_eq!(file_names.len(), 6);

        let instrument_count = DEFAULT_LATIN_FONTS
            .iter()
            .filter(|font| font.family == "Instrument Sans")
            .count();
        let jetbrains_count = DEFAULT_LATIN_FONTS
            .iter()
            .filter(|font| font.family == "JetBrains Mono")
            .count();
        let newsreader_count = DEFAULT_LATIN_FONTS
            .iter()
            .filter(|font| font.family == "Newsreader")
            .count();
        assert_eq!(instrument_count, 2);
        assert_eq!(jetbrains_count, 2);
        assert_eq!(newsreader_count, 2);
    }

    #[test]
    fn bundled_fonts_have_valid_sfnt_checksums_and_fvar() {
        for font in DEFAULT_LATIN_FONTS {
            assert!(!font.bytes.is_empty(), "{} is empty", font.file_name);
            let tables = read_tables(font.bytes);
            assert!(
                tables.contains_key(b"cmap"),
                "{} missing required cmap table",
                font.file_name
            );
            assert!(
                tables.contains_key(b"name"),
                "{} missing required name table",
                font.file_name
            );
            assert!(
                tables.contains_key(b"fvar"),
                "{} must be a variable font with an fvar table",
                font.file_name
            );

            for (tag, rec) in &tables {
                let mut table_bytes = font.bytes[rec.offset..rec.offset + rec.length].to_vec();
                if tag == b"head" {
                    assert!(
                        table_bytes.len() >= 54,
                        "{} head table shorter than 54 bytes",
                        font.file_name
                    );
                    table_bytes[8..12].fill(0);
                }
                assert_eq!(
                    sfnt_checksum(&table_bytes),
                    rec.checksum,
                    "{} table {:?} checksum mismatch",
                    font.file_name,
                    core::str::from_utf8(tag)
                );
            }

            let head = tables.get(b"head").expect("missing head table");
            let recorded_adj = u32::from_be_bytes(
                font.bytes[head.offset + 8..head.offset + 12]
                    .try_into()
                    .unwrap(),
            );
            let mut whole = font.bytes.to_vec();
            whole[head.offset + 8..head.offset + 12].fill(0);
            let expected_adj = HEAD_CHECKSUM_MAGIC.wrapping_sub(sfnt_checksum(&whole));
            assert_eq!(
                recorded_adj, expected_adj,
                "{} head.checkSumAdjustment mismatch",
                font.file_name
            );
        }
    }

    #[test]
    fn bundled_fonts_have_accurate_style_flags() {
        for font in DEFAULT_LATIN_FONTS {
            let tables = read_tables(font.bytes);
            let os2 = tables.get(b"OS/2").expect("missing OS/2 table");
            let head = tables.get(b"head").expect("missing head table");
            let weight = u16::from_be_bytes(
                font.bytes[os2.offset + 4..os2.offset + 6]
                    .try_into()
                    .unwrap(),
            );
            let fs_selection = u16::from_be_bytes(
                font.bytes[os2.offset + 62..os2.offset + 64]
                    .try_into()
                    .unwrap(),
            );
            let mac_style = u16::from_be_bytes(
                font.bytes[head.offset + 44..head.offset + 46]
                    .try_into()
                    .unwrap(),
            );

            assert_eq!(
                weight, 400,
                "{} OS/2.usWeightClass should default to 400 (got {weight})",
                font.file_name
            );
            assert_eq!(
                fs_selection & 0x0020,
                0,
                "{} OS/2.fsSelection BOLD bit must be clear (0x{fs_selection:04x})",
                font.file_name
            );
            assert_eq!(
                mac_style & 0x0001,
                0,
                "{} head.macStyle BOLD bit must be clear (0x{mac_style:04x})",
                font.file_name
            );

            let expect_italic = font.file_name.contains("Italic");
            if expect_italic {
                assert_ne!(
                    fs_selection & 0x0001,
                    0,
                    "{} OS/2.fsSelection ITALIC bit mismatch (0x{fs_selection:04x})",
                    font.file_name
                );
                assert_eq!(
                    fs_selection & 0x0040,
                    0,
                    "{} OS/2.fsSelection REGULAR bit must be clear on italic (0x{fs_selection:04x})",
                    font.file_name
                );
                assert_ne!(
                    mac_style & 0x0002,
                    0,
                    "{} head.macStyle ITALIC bit mismatch (0x{mac_style:04x})",
                    font.file_name
                );
            } else {
                assert!(
                    fs_selection == 0x00c0 || fs_selection == 0x0040,
                    "{} OS/2.fsSelection expected 0x00c0 or 0x0040 on upright (got 0x{fs_selection:04x})",
                    font.file_name
                );
                assert_eq!(
                    mac_style & 0x0002,
                    0,
                    "{} head.macStyle ITALIC bit must be clear on upright (0x{mac_style:04x})",
                    font.file_name
                );
            }
        }
    }

    #[test]
    fn bundled_fonts_total_size_within_budget() {
        let total_bytes: usize = DEFAULT_LATIN_FONTS
            .iter()
            .map(|font| font.bytes.len())
            .sum();
        assert!(total_bytes > 0);
        assert!(
            total_bytes <= MAX_BUNDLE_BYTES,
            "bundled Latin fonts total {total_bytes} bytes, exceeding {MAX_BUNDLE_BYTES}-byte budget"
        );
    }
}
