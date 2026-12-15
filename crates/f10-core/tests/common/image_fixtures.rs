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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JpegColorMode {
    Grayscale,
    YCbCr,
    Rgb,
    Cmyk,
    Ycck,
}

impl JpegColorMode {
    pub const ALL: [Self; 5] = [
        Self::Grayscale,
        Self::YCbCr,
        Self::Rgb,
        Self::Cmyk,
        Self::Ycck,
    ];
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

/// Encodes a deterministic lossless RGBA WebP of dimensions `width x height` with varying alpha.
pub fn make_webp_rgba(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let alpha = if x == 0 && y == 0 {
                0
            } else if x + 1 == width && y + 1 == height {
                255
            } else {
                (((x * 53 + y * 29 + 40) % 200) + 30) as u8
            };
            pixels.push(((x * 31 + 20) % 256) as u8);
            pixels.push(((y * 59 + 40) % 256) as u8);
            pixels.push((((x + y) * 37 + 90) % 256) as u8);
            pixels.push(alpha);
        }
    }
    let mut out = Vec::new();
    if let Err(err) = image_webp::WebPEncoder::new(&mut out).encode(
        &pixels,
        width,
        height,
        image_webp::ColorType::Rgba8,
    ) {
        panic!("valid RGBA WebP encode: {err}");
    }
    out
}

/// Builds a non-square (`24 x 16`, 3x2 MCUs) asymmetric baseline JPEG with distinct constant 8x8
/// block colors across all 4 corners, supporting Grayscale/YCbCr/RGB/CMYK/YCCK and EXIF `1..=8`.
pub fn make_asymmetric_jpeg(
    mode: JpegColorMode,
    endian: TiffByteOrder,
    orientation: u16,
) -> Vec<u8> {
    let tiff = make_tiff_orientation_payload(endian, orientation);
    let mut out = Vec::new();
    // SOI
    out.extend_from_slice(&[0xFF, 0xD8]);

    // APP1 Exif
    let Ok(app1_len) = u16::try_from(2 + 6 + tiff.len()) else {
        panic!("EXIF segment exceeds u16");
    };
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&app1_len.to_be_bytes());
    out.extend_from_slice(b"Exif\x00\x00");
    out.extend_from_slice(&tiff);

    // Optional Adobe APP14 marker for CMYK (transform=0) and YCCK (transform=2).
    match mode {
        JpegColorMode::Grayscale | JpegColorMode::YCbCr | JpegColorMode::Rgb => {}
        JpegColorMode::Cmyk => {
            out.extend_from_slice(&[
                0xFF, 0xEE, 0x00, 0x0E, b'A', b'd', b'o', b'b', b'e', 0x00, 0x64, 0x00, 0x00, 0x00,
                0x00, 0x00,
            ]);
        }
        JpegColorMode::Ycck => {
            out.extend_from_slice(&[
                0xFF, 0xEE, 0x00, 0x0E, b'A', b'd', b'o', b'b', b'e', 0x00, 0x64, 0x00, 0x00, 0x00,
                0x00, 0x02,
            ]);
        }
    }

    // DQT: table 0, 8-bit, DC quantizer = 8 (exact constant-block roundtrip), AC = 16.
    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00, 8]);
    out.extend_from_slice(&[16_u8; 63]);

    let comp_ids: &[u8] = match mode {
        JpegColorMode::Grayscale => &[1],
        JpegColorMode::YCbCr => &[1, 2, 3],
        JpegColorMode::Rgb => b"RGB",
        JpegColorMode::Cmyk | JpegColorMode::Ycck => &[1, 2, 3, 4],
    };
    let num_comps = comp_ids.len();

    // SOF0: 24x16 baseline DCT, 8-bit, 1x1 sampling, qtable 0 for all components.
    let sof_len = (8 + 3 * num_comps) as u16;
    out.extend_from_slice(&[0xFF, 0xC0]);
    out.extend_from_slice(&sof_len.to_be_bytes());
    out.push(8);
    out.extend_from_slice(&16_u16.to_be_bytes()); // height
    out.extend_from_slice(&24_u16.to_be_bytes()); // width
    out.push(num_comps as u8);
    for &id in comp_ids {
        out.extend_from_slice(&[id, 0x11, 0x00]);
    }

    // DHT: DC table 0 covering categories 0..=8 (no all-ones codeword).
    out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x1C, 0x00]);
    out.extend_from_slice(&[0, 1, 2, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&[0, 1, 2, 3, 4, 5, 6, 7, 8]);

    // DHT: AC table 0 (EOB = 0x00 -> code `0`, 1 bit).
    out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x10]);
    out.extend_from_slice(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.push(0x00);

    // SOS: interleaved scan across all components using DC=0, AC=0.
    let sos_len = (6 + 2 * num_comps) as u16;
    out.extend_from_slice(&[0xFF, 0xDA]);
    out.extend_from_slice(&sos_len.to_be_bytes());
    out.push(num_comps as u8);
    for &id in comp_ids {
        out.extend_from_slice(&[id, 0x00]);
    }
    out.extend_from_slice(&[0x00, 0x3F, 0x00]);

    // 6 distinct MCU blocks (3x2 grid): TL, TM, TR, BL, BM, BR.
    let blocks: [[u8; 4]; 6] = match mode {
        JpegColorMode::Grayscale => [
            [24, 0, 0, 0],
            [76, 0, 0, 0],
            [128, 0, 0, 0],
            [168, 0, 0, 0],
            [208, 0, 0, 0],
            [244, 0, 0, 0],
        ],
        JpegColorMode::YCbCr => [
            [60, 210, 90, 0],
            [110, 90, 210, 0],
            [170, 80, 90, 0],
            [210, 70, 180, 0],
            [140, 180, 190, 0],
            [230, 140, 110, 0],
        ],
        JpegColorMode::Rgb => [
            [220, 30, 40, 0],
            [40, 200, 50, 0],
            [30, 60, 230, 0],
            [240, 210, 20, 0],
            [190, 40, 210, 0],
            [20, 220, 230, 0],
        ],
        JpegColorMode::Cmyk => [
            [240, 40, 40, 255],
            [40, 220, 50, 240],
            [50, 70, 240, 230],
            [240, 220, 40, 220],
            [200, 50, 210, 210],
            [40, 230, 240, 200],
        ],
        JpegColorMode::Ycck => [
            [60, 210, 90, 240],
            [110, 90, 210, 230],
            [170, 80, 90, 220],
            [210, 70, 180, 210],
            [140, 180, 190, 200],
            [230, 140, 110, 190],
        ],
    };

    const DC_CODES: [(u32, u8); 9] = [
        (0b00, 2),
        (0b010, 3),
        (0b011, 3),
        (0b1000, 4),
        (0b1001, 4),
        (0b1010, 4),
        (0b1011, 4),
        (0b1100, 4),
        (0b1101, 4),
    ];

    let mut bit_buf: u32 = 0;
    let mut bit_count: u8 = 0;
    let write_bits = |buf: &mut Vec<u8>, bb: &mut u32, bc: &mut u8, bits: u32, len: u8| {
        *bb = (*bb << len) | (bits & ((1_u32 << len) - 1));
        *bc += len;
        while *bc >= 8 {
            *bc -= 8;
            let byte = ((*bb >> *bc) & 0xFF) as u8;
            buf.push(byte);
            if byte == 0xFF {
                buf.push(0x00);
            }
        }
    };

    let mut prev_dc = [0_i32; 4];
    for block in blocks {
        for (c, prev) in prev_dc.iter_mut().enumerate().take(num_comps) {
            let q_dc = i32::from(block[c]) - 128;
            let diff = q_dc - *prev;
            *prev = q_dc;

            let abs_diff = diff.unsigned_abs();
            let category = if abs_diff == 0 {
                0_usize
            } else {
                (32 - abs_diff.leading_zeros()) as usize
            };
            let (code, code_len) = DC_CODES[category];
            write_bits(&mut out, &mut bit_buf, &mut bit_count, code, code_len);
            if category > 0 {
                let extra = if diff > 0 {
                    diff as u32
                } else {
                    (diff + (1_i32 << category) - 1) as u32
                };
                write_bits(
                    &mut out,
                    &mut bit_buf,
                    &mut bit_count,
                    extra,
                    category as u8,
                );
            }
            // AC EOB (1 bit `0`).
            write_bits(&mut out, &mut bit_buf, &mut bit_count, 0, 1);
        }
    }

    if bit_count > 0 {
        let pad_len = 8 - bit_count;
        let pad_ones = (1_u32 << pad_len) - 1;
        write_bits(&mut out, &mut bit_buf, &mut bit_count, pad_ones, pad_len);
    }

    // EOI
    out.extend_from_slice(&[0xFF, 0xD9]);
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
