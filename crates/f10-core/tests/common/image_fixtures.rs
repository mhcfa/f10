//! Deterministic pure-Rust PNG, JPEG (+ EXIF), WebP, GIF, and SVG(Z) test fixtures
//! (zero `unwrap`/`expect` for integration-test clippy parity).

use std::io::Write as _;

use flate2::Compression;
use flate2::write::GzEncoder;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiffByteOrder {
    Little,
    Big,
}

/// Encodes a deterministic RGB PNG of dimensions `width x height`.
pub fn make_png_rgb(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = match encoder.write_header() {
            Ok(w) => w,
            Err(err) => panic!("valid PNG header: {err}"),
        };
        let mut pixels = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.push(((x * 37 + 16) % 256) as u8);
                pixels.push(((y * 53 + 32) % 256) as u8);
                pixels.push((((x + y) * 29 + 64) % 256) as u8);
            }
        }
        if let Err(err) = writer.write_image_data(&pixels) {
            panic!("valid PNG body: {err}");
        }
    }
    out
}

/// Encodes a deterministic RGBA PNG with semi-transparent pixels.
pub fn make_png_rgba(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = match encoder.write_header() {
            Ok(w) => w,
            Err(err) => panic!("valid PNG header: {err}"),
        };
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.push(((x * 41) % 256) as u8);
                pixels.push(((y * 61) % 256) as u8);
                pixels.push(180);
                pixels.push(200);
            }
        }
        if let Err(err) = writer.write_image_data(&pixels) {
            panic!("valid PNG body: {err}");
        }
    }
    out
}

/// Encodes a deterministic lossless RGB WebP of dimensions `width x height`.
pub fn make_webp_rgb(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.push(((x * 23 + 40) % 256) as u8);
            pixels.push(((y * 47 + 80) % 256) as u8);
            pixels.push(140);
        }
    }
    let mut out = Vec::new();
    if let Err(err) = image_webp::WebPEncoder::new(&mut out).encode(
        &pixels,
        width,
        height,
        image_webp::ColorType::Rgb8,
    ) {
        panic!("valid WebP encode: {err}");
    }
    out
}

/// Builds a minimal spec-compliant baseline grayscale JPEG (`SOI + DQT + SOF0 + DHT + SOS + scan + EOI`).
pub fn make_jpeg(width: u16, height: u16) -> Vec<u8> {
    make_jpeg_inner(width, height, None)
}

/// Builds a minimal baseline JPEG with a TIFF EXIF APP1 segment carrying orientation `1..=8`.
pub fn make_jpeg_with_orientation(
    width: u16,
    height: u16,
    endian: TiffByteOrder,
    orientation: u16,
) -> Vec<u8> {
    let tiff = make_tiff_orientation_payload(endian, orientation);
    make_jpeg_with_app1_exif(width, height, &tiff)
}

/// Builds a minimal baseline JPEG with raw TIFF bytes embedded inside an `Exif\0\0` APP1 segment.
pub fn make_jpeg_with_app1_exif(width: u16, height: u16, tiff_payload: &[u8]) -> Vec<u8> {
    make_jpeg_inner(width, height, Some(tiff_payload))
}

/// Constructs a raw TIFF header + IFD0 carrying a single orientation tag (`0x0112`).
pub fn make_tiff_orientation_payload(endian: TiffByteOrder, orientation: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(26);
    let push_u16 = |buf: &mut Vec<u8>, v: u16| match endian {
        TiffByteOrder::Little => buf.extend_from_slice(&v.to_le_bytes()),
        TiffByteOrder::Big => buf.extend_from_slice(&v.to_be_bytes()),
    };
    let push_u32 = |buf: &mut Vec<u8>, v: u32| match endian {
        TiffByteOrder::Little => buf.extend_from_slice(&v.to_le_bytes()),
        TiffByteOrder::Big => buf.extend_from_slice(&v.to_be_bytes()),
    };

    match endian {
        TiffByteOrder::Little => out.extend_from_slice(b"II"),
        TiffByteOrder::Big => out.extend_from_slice(b"MM"),
    }
    push_u16(&mut out, 42); // TIFF magic
    push_u32(&mut out, 8); // IFD0 offset
    push_u16(&mut out, 1); // 1 IFD0 entry
    push_u16(&mut out, 0x0112); // Orientation tag
    push_u16(&mut out, 3); // SHORT
    push_u32(&mut out, 1); // count = 1
    push_u16(&mut out, orientation); // inline value
    push_u16(&mut out, 0); // padding
    push_u32(&mut out, 0); // next IFD offset = 0
    out
}

fn make_jpeg_inner(width: u16, height: u16, exif_tiff: Option<&[u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    // SOI
    out.extend_from_slice(&[0xFF, 0xD8]);

    // Optional APP1 Exif segment
    if let Some(tiff) = exif_tiff {
        let Ok(seg_len) = u16::try_from(2 + 6 + tiff.len()) else {
            panic!("EXIF segment exceeds u16");
        };
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&seg_len.to_be_bytes());
        out.extend_from_slice(b"Exif\x00\x00");
        out.extend_from_slice(tiff);
    }

    // DQT: table 0, 8-bit, all entries = 16
    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00]);
    out.extend_from_slice(&[16_u8; 64]);

    // SOF0: baseline DCT, 8-bit, 1 grayscale component (sampling 1x1, qtable 0)
    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08]);
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&[0x01, 0x01, 0x11, 0x00]);

    // DHT: DC table 0 (1 symbol 0x00 -> code `0`, 1 bit)
    out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x00]);
    out.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.push(0x00);

    // DHT: AC table 0 (1 symbol 0x00 = EOB -> code `0`, 1 bit)
    out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x10]);
    out.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.push(0x00);

    // SOS: 1 component, DC=0, AC=0, Ss=0, Se=63, Ah/Al=0
    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);

    // Scan data: 2 zero bits per 8x8 MCU (DC diff=0, AC EOB), 1-padded to byte boundary.
    let mcu_cols = usize::from(width).div_ceil(8);
    let mcu_rows = usize::from(height).div_ceil(8);
    let total_zero_bits = mcu_cols * mcu_rows * 2;
    let full_zero_bytes = total_zero_bits / 8;
    let rem_zero_bits = total_zero_bits % 8;
    out.extend(std::iter::repeat_n(0x00_u8, full_zero_bytes));
    if rem_zero_bits > 0 {
        let pad_ones = (1_u8 << (8 - rem_zero_bits)) - 1;
        out.push(pad_ones);
    }

    // EOI
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

/// Minimal GIF89a 1x1 payload (rejected by `f10-core` as unsupported).
pub fn make_gif89a_bytes() -> Vec<u8> {
    vec![
        b'G', b'I', b'F', b'8', b'9', b'a', 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xFF, 0xFF, 0xFF, 0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02,
        0x02, 0x44, 0x01, 0x00, 0x3B,
    ]
}

/// Gzip-compresses an SVG document into SVGZ bytes (`\x1F\x8B` magic header).
pub fn make_svgz(svg: &str) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    if let Err(err) = encoder.write_all(svg.as_bytes()) {
        panic!("gzip write: {err}");
    }
    match encoder.finish() {
        Ok(bytes) => bytes,
        Err(err) => panic!("gzip finish: {err}"),
    }
}

/// Encodes raw bytes as standard RFC 4648 base64 for embedded SVG `data:` URI test fixtures.
#[cfg(feature = "svg")]
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(char::from(TABLE[((n >> 18) & 0x3F) as usize]));
        out.push(char::from(TABLE[((n >> 12) & 0x3F) as usize]));
        if chunk.len() > 1 {
            out.push(char::from(TABLE[((n >> 6) & 0x3F) as usize]));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(TABLE[(n & 0x3F) as usize]));
        } else {
            out.push('=');
        }
    }
    out
}
