//! Deterministic pure-Rust ZIP archive writer for OOXML (`.pptx`) packages.

use std::borrow::Cow;
use std::io::Write as _;

use flate2::Compression;
use flate2::write::DeflateEncoder;
use indexmap::IndexSet;

use crate::error::F10Error;

const LOCAL_FILE_HEADER_SIG: u32 = 0x0403_4B50;
const CENTRAL_DIR_HEADER_SIG: u32 = 0x0201_4B50;
const END_OF_CENTRAL_DIR_SIG: u32 = 0x0605_4B50;

const ZIP_VERSION_NEEDED: u16 = 20;
const ZIP_VERSION_MADE_BY_UNIX: u16 = (3 << 8) | ZIP_VERSION_NEEDED;
const ZIP_FLAG_UTF8: u16 = 0x0800;

/// Fixed DOS modification time: `00:00:00`.
const FIXED_DOS_TIME: u16 = 0x0000;
/// Fixed DOS modification date: `1980-01-01` (`(0 << 9) | (1 << 5) | 1`).
const FIXED_DOS_DATE: u16 = 0x0021;
/// Fixed Unix regular-file external attributes (`S_IFREG | 0o644`).
const FIXED_UNIX_EXTERNAL_ATTR: u32 = 0o100_644_u32 << 16;

/// Compression strategy for an individual ZIP archive entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ZipCompression {
    #[cfg(test)]
    Store,
    Deflate,
}

struct CentralDirEntry {
    name: String,
    flags: u16,
    method: u16,
    crc32: u32,
    compressed_size: u32,
    uncompressed_size: u32,
    local_header_offset: u32,
}

/// Deterministic in-memory ZIP writer with fixed timestamps, exact headers (no data descriptors),
/// and strict entry-name and 32-bit ZIP bounds checks.
pub(super) struct ZipWriter {
    buf: Vec<u8>,
    entries: Vec<CentralDirEntry>,
    seen_names: IndexSet<String>,
}

impl ZipWriter {
    pub(super) fn new() -> Self {
        Self {
            buf: Vec::new(),
            entries: Vec::new(),
            seen_names: IndexSet::new(),
        }
    }

    pub(super) fn add_entry(
        &mut self,
        name: &str,
        data: &[u8],
        compression: ZipCompression,
    ) -> Result<(), F10Error> {
        validate_entry_name(name)?;
        if !self.seen_names.insert(name.to_owned()) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("duplicate ZIP entry name `{name}`"),
            });
        }
        if self.entries.len() >= usize::from(u16::MAX) {
            return Err(F10Error::PptxEmitFailed {
                reason: "ZIP archive entry count exceeds 16-bit ZIP limit".to_owned(),
            });
        }

        let name_bytes = name.as_bytes();
        let name_len = u16::try_from(name_bytes.len()).map_err(|_| F10Error::PptxEmitFailed {
            reason: format!("ZIP entry name `{name}` exceeds 16-bit length limit"),
        })?;
        let local_header_offset =
            u32::try_from(self.buf.len()).map_err(|_| F10Error::PptxEmitFailed {
                reason: "ZIP archive offset exceeds 32-bit ZIP limit".to_owned(),
            })?;
        let uncompressed_size =
            u32::try_from(data.len()).map_err(|_| F10Error::PptxEmitFailed {
                reason: format!("ZIP entry `{name}` uncompressed size exceeds 32-bit ZIP limit"),
            })?;

        let crc32 = crc32fast::hash(data);
        let (method, payload): (u16, Cow<'_, [u8]>) = match compression {
            #[cfg(test)]
            ZipCompression::Store => (0_u16, Cow::Borrowed(data)),
            ZipCompression::Deflate => {
                let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
                encoder
                    .write_all(data)
                    .map_err(|err| F10Error::PptxEmitFailed {
                        reason: format!("failed to deflate ZIP entry `{name}`: {err}"),
                    })?;
                let compressed = encoder.finish().map_err(|err| F10Error::PptxEmitFailed {
                    reason: format!("failed to finish deflating ZIP entry `{name}`: {err}"),
                })?;
                (8_u16, Cow::Owned(compressed))
            }
        };

        let compressed_size =
            u32::try_from(payload.len()).map_err(|_| F10Error::PptxEmitFailed {
                reason: format!("ZIP entry `{name}` compressed size exceeds 32-bit ZIP limit"),
            })?;
        let flags = if name.is_ascii() {
            0_u16
        } else {
            ZIP_FLAG_UTF8
        };

        // Ensure adding local header + payload stays within u32 bounds for subsequent entries.
        let next_len = self
            .buf
            .len()
            .checked_add(30)
            .and_then(|n| n.checked_add(name_bytes.len()))
            .and_then(|n| n.checked_add(payload.len()))
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: "ZIP archive size overflows usize".to_owned(),
            })?;
        if u32::try_from(next_len).is_err() {
            return Err(F10Error::PptxEmitFailed {
                reason: "ZIP archive exceeds 32-bit size limit".to_owned(),
            });
        }

        // Local file header (30 bytes + filename + payload).
        push_u32(&mut self.buf, LOCAL_FILE_HEADER_SIG);
        push_u16(&mut self.buf, ZIP_VERSION_NEEDED);
        push_u16(&mut self.buf, flags);
        push_u16(&mut self.buf, method);
        push_u16(&mut self.buf, FIXED_DOS_TIME);
        push_u16(&mut self.buf, FIXED_DOS_DATE);
        push_u32(&mut self.buf, crc32);
        push_u32(&mut self.buf, compressed_size);
        push_u32(&mut self.buf, uncompressed_size);
        push_u16(&mut self.buf, name_len);
        push_u16(&mut self.buf, 0_u16); // extra field length
        self.buf.extend_from_slice(name_bytes);
        self.buf.extend_from_slice(&payload);

        self.entries.push(CentralDirEntry {
            name: name.to_owned(),
            flags,
            method,
            crc32,
            compressed_size,
            uncompressed_size,
            local_header_offset,
        });

        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<Vec<u8>, F10Error> {
        let entry_count =
            u16::try_from(self.entries.len()).map_err(|_| F10Error::PptxEmitFailed {
                reason: "ZIP archive entry count exceeds 16-bit ZIP limit".to_owned(),
            })?;
        let cd_start = self.buf.len();
        let cd_offset = u32::try_from(cd_start).map_err(|_| F10Error::PptxEmitFailed {
            reason: "ZIP central directory offset exceeds 32-bit ZIP limit".to_owned(),
        })?;

        for entry in &self.entries {
            let name_bytes = entry.name.as_bytes();
            let name_len =
                u16::try_from(name_bytes.len()).map_err(|_| F10Error::PptxEmitFailed {
                    reason: format!(
                        "ZIP entry name `{}` exceeds 16-bit length limit",
                        entry.name
                    ),
                })?;
            push_u32(&mut self.buf, CENTRAL_DIR_HEADER_SIG);
            push_u16(&mut self.buf, ZIP_VERSION_MADE_BY_UNIX);
            push_u16(&mut self.buf, ZIP_VERSION_NEEDED);
            push_u16(&mut self.buf, entry.flags);
            push_u16(&mut self.buf, entry.method);
            push_u16(&mut self.buf, FIXED_DOS_TIME);
            push_u16(&mut self.buf, FIXED_DOS_DATE);
            push_u32(&mut self.buf, entry.crc32);
            push_u32(&mut self.buf, entry.compressed_size);
            push_u32(&mut self.buf, entry.uncompressed_size);
            push_u16(&mut self.buf, name_len);
            push_u16(&mut self.buf, 0_u16); // extra field length
            push_u16(&mut self.buf, 0_u16); // file comment length
            push_u16(&mut self.buf, 0_u16); // disk number start
            push_u16(&mut self.buf, 0_u16); // internal file attributes
            push_u32(&mut self.buf, FIXED_UNIX_EXTERNAL_ATTR);
            push_u32(&mut self.buf, entry.local_header_offset);
            self.buf.extend_from_slice(name_bytes);
        }

        let cd_size_usize = self.buf.len().saturating_sub(cd_start);
        let cd_size = u32::try_from(cd_size_usize).map_err(|_| F10Error::PptxEmitFailed {
            reason: "ZIP central directory size exceeds 32-bit ZIP limit".to_owned(),
        })?;

        // End of central directory record (22 bytes).
        push_u32(&mut self.buf, END_OF_CENTRAL_DIR_SIG);
        push_u16(&mut self.buf, 0_u16); // disk number
        push_u16(&mut self.buf, 0_u16); // disk with central directory
        push_u16(&mut self.buf, entry_count);
        push_u16(&mut self.buf, entry_count);
        push_u32(&mut self.buf, cd_size);
        push_u32(&mut self.buf, cd_offset);
        push_u16(&mut self.buf, 0_u16); // comment length

        Ok(self.buf)
    }
}

fn validate_entry_name(name: &str) -> Result<(), F10Error> {
    if name.is_empty() {
        return Err(F10Error::PptxEmitFailed {
            reason: "ZIP entry name must not be empty".to_owned(),
        });
    }
    if name.len() > usize::from(u16::MAX) {
        return Err(F10Error::PptxEmitFailed {
            reason: "ZIP entry name exceeds 16-bit length limit".to_owned(),
        });
    }
    if name.starts_with('/') || name.ends_with('/') || name.contains('\\') {
        return Err(F10Error::PptxEmitFailed {
            reason: format!("malformed ZIP entry name `{name}`"),
        });
    }
    if let Some(ctrl) = name.chars().find(|ch| ch.is_control()) {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "ZIP entry name `{name}` contains forbidden control character U+{:04X}",
                u32::from(ctrl)
            ),
        });
    }
    for segment in name.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("malformed ZIP entry path segment in `{name}`"),
            });
        }
    }
    Ok(())
}

fn push_u16(buf: &mut Vec<u8>, value: u16) {
    buf.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, value: u32) {
    buf.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use flate2::read::DeflateDecoder;

    use crate::compiler::emit::pptx::zip::{
        CENTRAL_DIR_HEADER_SIG, END_OF_CENTRAL_DIR_SIG, FIXED_DOS_DATE, FIXED_DOS_TIME,
        FIXED_UNIX_EXTERNAL_ATTR, LOCAL_FILE_HEADER_SIG, ZIP_FLAG_UTF8, ZipCompression, ZipWriter,
    };
    use crate::error::ErrorCode;

    fn read_le_u16(bytes: &[u8], off: usize) -> u16 {
        u16::from_le_bytes([bytes[off], bytes[off + 1]])
    }

    fn read_le_u32(bytes: &[u8], off: usize) -> u32 {
        u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
    }

    #[test]
    fn zip_writer_is_deterministic_and_writes_valid_store_and_deflate_entries() {
        let build = || {
            let mut zw = ZipWriter::new();
            zw.add_entry("a.txt", b"hello store", ZipCompression::Store)
                .unwrap();
            zw.add_entry(
                "ppt/slides/slide1.xml",
                b"<p:sld>repeated repeated repeated repeated</p:sld>",
                ZipCompression::Deflate,
            )
            .unwrap();
            zw.add_entry(
                "non_ascii/\u{4E2D}\u{6587}.txt",
                b"utf8",
                ZipCompression::Store,
            )
            .unwrap();
            zw.finish().unwrap()
        };

        let first = build();
        let second = build();
        assert_eq!(first, second);

        let eocd_off = first.len() - 22;
        assert_eq!(read_le_u32(&first, eocd_off), END_OF_CENTRAL_DIR_SIG);
        assert_eq!(read_le_u16(&first, eocd_off + 8), 3);
        assert_eq!(read_le_u16(&first, eocd_off + 10), 3);
        let cd_size = read_le_u32(&first, eocd_off + 12) as usize;
        let cd_off = read_le_u32(&first, eocd_off + 16) as usize;
        assert_eq!(cd_off + cd_size, eocd_off);

        let mut cursor = cd_off;
        let expected: [(&str, u16, u16, &[u8]); 3] = [
            ("a.txt", 0, 0, b"hello store"),
            (
                "ppt/slides/slide1.xml",
                0,
                8,
                b"<p:sld>repeated repeated repeated repeated</p:sld>",
            ),
            ("non_ascii/\u{4E2D}\u{6587}.txt", ZIP_FLAG_UTF8, 0, b"utf8"),
        ];
        for (exp_name, exp_flags, exp_method, exp_data) in expected {
            assert_eq!(read_le_u32(&first, cursor), CENTRAL_DIR_HEADER_SIG);
            assert_eq!(read_le_u16(&first, cursor + 8), exp_flags);
            assert_eq!(read_le_u16(&first, cursor + 8) & 0x0008, 0);
            assert_eq!(read_le_u16(&first, cursor + 10), exp_method);
            assert_eq!(read_le_u16(&first, cursor + 12), FIXED_DOS_TIME);
            assert_eq!(read_le_u16(&first, cursor + 14), FIXED_DOS_DATE);
            let crc = read_le_u32(&first, cursor + 16);
            let comp_size = read_le_u32(&first, cursor + 20) as usize;
            let uncomp_size = read_le_u32(&first, cursor + 24) as usize;
            let name_len = read_le_u16(&first, cursor + 28) as usize;
            let ext_attr = read_le_u32(&first, cursor + 38);
            let local_off = read_le_u32(&first, cursor + 42) as usize;
            assert_eq!(ext_attr, FIXED_UNIX_EXTERNAL_ATTR);
            assert_eq!((ext_attr >> 16) & 0o777, 0o644);
            let name = std::str::from_utf8(&first[cursor + 46..cursor + 46 + name_len]).unwrap();
            assert_eq!(name, exp_name);
            cursor += 46 + name_len;

            // Verify matching local file header and payload decompression.
            assert_eq!(read_le_u32(&first, local_off), LOCAL_FILE_HEADER_SIG);
            assert_eq!(read_le_u16(&first, local_off + 6), exp_flags);
            assert_eq!(read_le_u16(&first, local_off + 8), exp_method);
            assert_eq!(read_le_u16(&first, local_off + 10), FIXED_DOS_TIME);
            assert_eq!(read_le_u16(&first, local_off + 12), FIXED_DOS_DATE);
            assert_eq!(read_le_u32(&first, local_off + 14), crc);
            assert_eq!(read_le_u32(&first, local_off + 18) as usize, comp_size);
            assert_eq!(read_le_u32(&first, local_off + 22) as usize, uncomp_size);
            let payload_start = local_off + 30 + name_len;
            let payload = &first[payload_start..payload_start + comp_size];
            let raw = if exp_method == 0 {
                payload.to_vec()
            } else {
                let mut dec = DeflateDecoder::new(payload);
                let mut out = Vec::new();
                dec.read_to_end(&mut out).unwrap();
                out
            };
            assert_eq!(raw.as_slice(), exp_data);
            assert_eq!(crc32fast::hash(&raw), crc);
        }
        assert_eq!(cursor, eocd_off);
    }

    #[test]
    fn zip_writer_rejects_duplicate_and_malformed_entry_names() {
        let mut zw = ZipWriter::new();
        zw.add_entry("a.xml", b"x", ZipCompression::Store).unwrap();
        let dup = zw
            .add_entry("a.xml", b"y", ZipCompression::Store)
            .unwrap_err();
        assert_eq!(dup.code(), ErrorCode::PptxEmitFailed);
        assert!(dup.to_string().contains("duplicate"));

        for bad in [
            "",
            "/leading.xml",
            "trailing/",
            "back\\slash.xml",
            "double//slash.xml",
            "dot/./file.xml",
            "parent/../file.xml",
            "ctrl\0name.xml",
            "ctrl\nname.xml",
        ] {
            let mut local = ZipWriter::new();
            let err = local
                .add_entry(bad, b"x", ZipCompression::Store)
                .unwrap_err();
            assert_eq!(err.code(), ErrorCode::PptxEmitFailed, "for `{bad:?}`");
        }
    }
}
