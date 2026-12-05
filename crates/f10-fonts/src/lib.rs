//! Bundled default Latin fonts for `f10` (SIL OFL 1.1).
//!
//! Pure zero-dependency crate exposing static font byte slices via `include_bytes!`.
//!
//! Provenance:
//! - `Instrument Sans` (6 static `.ttf` faces): `Instrument/instrument-sans@7fa22308`
//!   (`OFL-InstrumentSans.txt`, no Reserved Font Name).
//!   - Origin metadata fix on `InstrumentSans-Italic.ttf`: upstream sets
//!     `OS/2.fsSelection = 0x00c0` (`REGULAR`, `ITALIC = false`) and `head.macStyle = 0x0000`
//!     despite `name.17 = "Italic"` and `post.italicAngle = -13.0`; patched in place to
//!     `OS/2.fsSelection = 0x0081` (`ITALIC | USE_TYPO_METRICS`), `head.macStyle = 0x0002`
//!     (`ITALIC`), with recomputed `OS/2`, `head`, and `head.checkSumAdjustment` checksums.
//! - `IBM Plex Mono` (2 static `.ttf` faces): `google/fonts` `ofl/ibmplexmono`
//!   (`OFL-IBMPlexMono.txt`).
//! - `Newsreader 16pt` (4 static `.ttf` faces): `ProductionType/Newsreader@cfcb4f7a`
//!   (`OFL-Newsreader.txt`, no Reserved Font Name; optical size `16pt` kept verbatim).

/// A bundled static font face with its source filename, family name, and raw bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundledFont {
    pub file_name: &'static str,
    pub family: &'static str,
    pub bytes: &'static [u8],
}

/// 12 static OFL-1.1 Latin faces (~1,306 KiB total):
/// - Instrument Sans: Regular, Italic, Medium, SemiBold, Bold, BoldItalic
/// - IBM Plex Mono: Regular, Bold
/// - Newsreader 16pt: Regular, Italic, Bold, BoldItalic
pub const DEFAULT_LATIN_FONTS: &[BundledFont] = &[
    BundledFont {
        file_name: "InstrumentSans-Regular.ttf",
        family: "Instrument Sans",
        bytes: include_bytes!("../fonts/InstrumentSans-Regular.ttf"),
    },
    BundledFont {
        file_name: "InstrumentSans-Italic.ttf",
        family: "Instrument Sans",
        bytes: include_bytes!("../fonts/InstrumentSans-Italic.ttf"),
    },
    BundledFont {
        file_name: "InstrumentSans-Medium.ttf",
        family: "Instrument Sans",
        bytes: include_bytes!("../fonts/InstrumentSans-Medium.ttf"),
    },
    BundledFont {
        file_name: "InstrumentSans-SemiBold.ttf",
        family: "Instrument Sans",
        bytes: include_bytes!("../fonts/InstrumentSans-SemiBold.ttf"),
    },
    BundledFont {
        file_name: "InstrumentSans-Bold.ttf",
        family: "Instrument Sans",
        bytes: include_bytes!("../fonts/InstrumentSans-Bold.ttf"),
    },
    BundledFont {
        file_name: "InstrumentSans-BoldItalic.ttf",
        family: "Instrument Sans",
        bytes: include_bytes!("../fonts/InstrumentSans-BoldItalic.ttf"),
    },
    BundledFont {
        file_name: "IBMPlexMono-Regular.ttf",
        family: "IBM Plex Mono",
        bytes: include_bytes!("../fonts/IBMPlexMono-Regular.ttf"),
    },
    BundledFont {
        file_name: "IBMPlexMono-Bold.ttf",
        family: "IBM Plex Mono",
        bytes: include_bytes!("../fonts/IBMPlexMono-Bold.ttf"),
    },
    BundledFont {
        file_name: "Newsreader16pt-Regular.ttf",
        family: "Newsreader 16pt",
        bytes: include_bytes!("../fonts/Newsreader16pt-Regular.ttf"),
    },
    BundledFont {
        file_name: "Newsreader16pt-Italic.ttf",
        family: "Newsreader 16pt",
        bytes: include_bytes!("../fonts/Newsreader16pt-Italic.ttf"),
    },
    BundledFont {
        file_name: "Newsreader16pt-Bold.ttf",
        family: "Newsreader 16pt",
        bytes: include_bytes!("../fonts/Newsreader16pt-Bold.ttf"),
    },
    BundledFont {
        file_name: "Newsreader16pt-BoldItalic.ttf",
        family: "Newsreader 16pt",
        bytes: include_bytes!("../fonts/Newsreader16pt-BoldItalic.ttf"),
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
    const MAX_BUNDLE_BYTES: usize = 1350 * 1024;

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
        assert_eq!(DEFAULT_LATIN_FONTS.len(), 12);

        let file_names: BTreeSet<&str> = DEFAULT_LATIN_FONTS
            .iter()
            .map(|font| font.file_name)
            .collect();
        assert_eq!(file_names.len(), 12);

        let instrument_count = DEFAULT_LATIN_FONTS
            .iter()
            .filter(|font| font.family == "Instrument Sans")
            .count();
        let plex_count = DEFAULT_LATIN_FONTS
            .iter()
            .filter(|font| font.family == "IBM Plex Mono")
            .count();
        let newsreader_count = DEFAULT_LATIN_FONTS
            .iter()
            .filter(|font| font.family == "Newsreader 16pt")
            .count();
        assert_eq!(instrument_count, 6);
        assert_eq!(plex_count, 2);
        assert_eq!(newsreader_count, 4);
    }

    #[test]
    fn bundled_fonts_have_valid_sfnt_checksums_and_no_fvar() {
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
                !tables.contains_key(b"fvar"),
                "{} must be a static font without an fvar table",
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

            let expect_bold = font.file_name.contains("-Bold");
            assert_eq!(
                weight == 700,
                expect_bold,
                "{} OS/2.usWeightClass bold mismatch ({weight})",
                font.file_name
            );
            assert_eq!(
                fs_selection & 0x0020 != 0,
                expect_bold,
                "{} OS/2.fsSelection BOLD bit mismatch (0x{fs_selection:04x})",
                font.file_name
            );
            assert_eq!(
                mac_style & 0x0001 != 0,
                expect_bold,
                "{} head.macStyle BOLD bit mismatch (0x{mac_style:04x})",
                font.file_name
            );

            let expect_italic = font.file_name.contains("Italic");
            assert_eq!(
                fs_selection & 0x0001 != 0,
                expect_italic,
                "{} OS/2.fsSelection ITALIC bit mismatch (0x{fs_selection:04x})",
                font.file_name
            );
            assert_eq!(
                mac_style & 0x0002 != 0,
                expect_italic,
                "{} head.macStyle ITALIC bit mismatch (0x{mac_style:04x})",
                font.file_name
            );

            if font.file_name == "InstrumentSans-Italic.ttf" {
                assert_eq!(fs_selection, 0x0081);
                assert_eq!(mac_style, 0x0002);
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
