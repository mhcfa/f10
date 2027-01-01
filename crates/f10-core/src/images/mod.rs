//! Hermetic in-memory image asset container and Pass 2 raster/EXIF/SVG decoder.

#[cfg(feature = "svg")]
mod svg;

use std::fmt;
use std::io::Cursor;
use std::sync::Arc;

use indexmap::IndexMap;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::fonts::FontSet;
#[cfg(all(feature = "raster", feature = "svg"))]
pub(crate) use svg::is_svg_image_wrapper_group;
#[cfg(feature = "svg")]
pub(crate) use svg::{
    IndexedSvgElementKind, MAX_SVG_COORD, index_svg_elements, svg_element_page_rect,
};
#[cfg(all(feature = "svg", any(feature = "pptx", test)))]
pub(crate) use svg::{extract_plain_svg_bytes, svg_requires_raster_fallback};

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ImageBytes>();
    assert_send_sync::<ImageAssets>();
    assert_send_sync::<DecodedImage>();
};

/// Upper bound on single raster decoded pixel buffer validation (256 MiB) to guard against
/// corrupt header dimensions causing out-of-memory allocations.
const MAX_RASTER_DECODE_BYTES: usize = 256 * 1024 * 1024;

/// Shared, zero-copy image byte buffer accepted by `ImageAssets::insert`.
#[derive(Clone)]
pub struct ImageBytes(Arc<dyn AsRef<[u8]> + Send + Sync>);

impl ImageBytes {
    pub(crate) fn shared(&self) -> Arc<dyn AsRef<[u8]> + Send + Sync> {
        Arc::clone(&self.0)
    }

    #[cfg(feature = "svg")]
    pub(crate) fn from_shared(shared: Arc<dyn AsRef<[u8]> + Send + Sync>) -> Self {
        Self(shared)
    }
}

impl fmt::Debug for ImageBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageBytes")
            .field("len", &self.as_ref().len())
            .finish()
    }
}

impl AsRef<[u8]> for ImageBytes {
    fn as_ref(&self) -> &[u8] {
        (*self.0).as_ref()
    }
}

#[cfg(test)]
impl PartialEq for ImageBytes {
    fn eq(&self, other: &Self) -> bool {
        self.as_ref() == other.as_ref()
    }
}

impl From<&'static [u8]> for ImageBytes {
    fn from(bytes: &'static [u8]) -> Self {
        Self(Arc::new(bytes))
    }
}

impl From<Vec<u8>> for ImageBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self(Arc::new(bytes))
    }
}

impl From<Arc<[u8]>> for ImageBytes {
    fn from(bytes: Arc<[u8]>) -> Self {
        Self(Arc::new(bytes))
    }
}

/// Per-compile in-memory image asset bundle keyed by `ImageSpec.key`.
///
/// Entries are stored lazily on `insert()` without parsing; Pass 2 decodes only assets
/// referenced by the document in deterministic pre-order AST traversal order.
#[derive(Debug, Clone, Default)]
pub struct ImageAssets {
    entries: IndexMap<String, ImageBytes>,
}

impl ImageAssets {
    /// Creates an empty `ImageAssets` bundle.
    pub fn new() -> Self {
        Self {
            entries: IndexMap::new(),
        }
    }

    /// Inserts raw image bytes for `key`, returning any previous value for that key.
    pub fn insert(
        &mut self,
        key: impl Into<String>,
        data: impl Into<ImageBytes>,
    ) -> Option<ImageBytes> {
        self.entries.insert(key.into(), data.into())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    pub fn get(&self, key: &str) -> Option<&[u8]> {
        self.entries.get(key).map(AsRef::as_ref)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &[u8])> {
        self.entries
            .iter()
            .map(|(key, bytes)| (key.as_str(), bytes.as_ref()))
    }

    pub(crate) fn get_bytes(&self, key: &str) -> Option<&ImageBytes> {
        self.entries.get(key)
    }
}

/// Supported decoded image formats detected strictly from magic bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ImageFormat {
    Png,
    Jpeg,
    Webp,
    Svg,
}

/// EXIF IFD0 tag `0x0112` orientation values (`1..=8`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) enum ExifOrientation {
    #[default]
    Normal, // 1
    FlipH,       // 2
    Rotate180,   // 3
    FlipV,       // 4
    Transpose,   // 5 (swaps axes)
    Rotate90Cw,  // 6 (swaps axes)
    Transverse,  // 7 (swaps axes)
    Rotate270Cw, // 8 (swaps axes)
}

impl ExifOrientation {
    pub(crate) const fn from_tag(tag: u16) -> Option<Self> {
        match tag {
            1 => Some(Self::Normal),
            2 => Some(Self::FlipH),
            3 => Some(Self::Rotate180),
            4 => Some(Self::FlipV),
            5 => Some(Self::Transpose),
            6 => Some(Self::Rotate90Cw),
            7 => Some(Self::Transverse),
            8 => Some(Self::Rotate270Cw),
            _ => None,
        }
    }

    pub(crate) const fn swaps_axes(self) -> bool {
        match self {
            Self::Normal | Self::FlipH | Self::Rotate180 | Self::FlipV => false,
            Self::Transpose | Self::Rotate90Cw | Self::Transverse | Self::Rotate270Cw => true,
        }
    }
}

/// Output pixel layout produced by shared raster decoders (`decode_png_pixels` / `decode_jpeg_pixels` / `decode_webp_pixels`).
#[cfg(any(feature = "pptx", feature = "raster", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecodedPixelFormat {
    Gray8,
    Rgb8,
    Rgba8,
}

/// Decoded raw pixel buffer + metadata produced by shared raster decoders.
#[cfg(any(feature = "pptx", feature = "raster", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DecodedRasterPixels {
    pub width: u32,
    pub height: u32,
    pub format: DecodedPixelFormat,
    pub pixels: Vec<u8>,
    pub orientation: ExifOrientation,
}

/// Decoded media payload cached on `BoundImageAsset` for Pass 4 emission.
#[derive(Debug, Clone)]
pub(crate) enum DecodedImagePayload {
    Raster {
        image: krilla::image::Image,
        orientation: ExifOrientation,
    },
    #[cfg(feature = "svg")]
    Svg {
        tree: Arc<usvg::Tree>,
        has_visible_content: bool,
        /// Conservative SVG-local bounding box `[left, top, right, bottom]` validated in Pass 2.
        content_bbox: [f32; 4],
    },
}

#[cfg(all(test, feature = "svg"))]
fn svg_fontdb_faces_eq(lhs: &usvg::fontdb::Database, rhs: &usvg::fontdb::Database) -> bool {
    lhs.len() == rhs.len()
        && lhs.faces().zip(rhs.faces()).all(|(a, b)| {
            a.index == b.index
                && a.families == b.families
                && a.post_script_name == b.post_script_name
                && a.style == b.style
                && a.weight == b.weight
                && a.stretch == b.stretch
        })
}

#[cfg(test)]
impl PartialEq for DecodedImagePayload {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Raster {
                    image: lhs_img,
                    orientation: lhs_ori,
                },
                Self::Raster {
                    image: rhs_img,
                    orientation: rhs_ori,
                },
            ) => lhs_img == rhs_img && lhs_ori == rhs_ori,
            #[cfg(feature = "svg")]
            (
                Self::Svg {
                    tree: lhs_tree,
                    has_visible_content: lhs_vis,
                    content_bbox: lhs_bbox,
                },
                Self::Svg {
                    tree: rhs_tree,
                    has_visible_content: rhs_vis,
                    content_bbox: rhs_bbox,
                },
            ) => {
                lhs_tree.size() == rhs_tree.size()
                    && lhs_vis == rhs_vis
                    && lhs_bbox == rhs_bbox
                    && svg_fontdb_faces_eq(lhs_tree.fontdb(), rhs_tree.fontdb())
            }
            #[cfg(feature = "svg")]
            (Self::Raster { .. }, Self::Svg { .. }) | (Self::Svg { .. }, Self::Raster { .. }) => {
                false
            }
        }
    }
}

/// Fully validated and decoded image metadata + payload produced in Pass 2.
#[derive(Debug, Clone)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct DecodedImage {
    pub format: ImageFormat,
    pub natural_width: f64,
    pub natural_height: f64,
    #[cfg(any(feature = "pptx", feature = "raster", test))]
    pub raw_bytes: ImageBytes,
    pub payload: DecodedImagePayload,
}

/// Sniffs format strictly from magic bytes (ignoring asset key naming/extensions).
pub(crate) fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(ImageFormat::Png);
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(ImageFormat::Jpeg);
    }
    if bytes.len() >= 12
        && bytes.get(0..4) == Some(b"RIFF".as_slice())
        && bytes.get(8..12) == Some(b"WEBP".as_slice())
    {
        return Some(ImageFormat::Webp);
    }
    if bytes.starts_with(&[0x1F, 0x8B]) {
        return Some(ImageFormat::Svg);
    }

    let without_bom = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let trimmed_start = without_bom
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(without_bom.len());
    let rest = &without_bom[trimmed_start..];
    if rest.starts_with(b"<svg")
        || rest.starts_with(b"<?xml")
        || rest.starts_with(b"<!--")
        || rest.starts_with(b"<!DOCTYPE")
        || rest.starts_with(b"<!doctype")
    {
        return Some(ImageFormat::Svg);
    }

    None
}

/// Eagerly validates and decodes raw image bytes into a Pass 2 `DecodedImage`.
pub(crate) fn decode_image(data: &ImageBytes, fonts: &FontSet) -> Result<DecodedImage, String> {
    let bytes = data.as_ref();
    if bytes.is_empty() {
        return Err("image data is empty".to_owned());
    }

    let Some(format) = detect_image_format(bytes) else {
        if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            return Err("unsupported image format: GIF is not supported".to_owned());
        }
        return Err("unrecognized or unsupported image format".to_owned());
    };

    match format {
        ImageFormat::Png => decode_png(data),
        ImageFormat::Jpeg => decode_jpeg(data),
        ImageFormat::Webp => decode_webp(data),
        ImageFormat::Svg => decode_svg_dispatch(data, fonts),
    }
}

#[cfg(feature = "svg")]
fn decode_svg_dispatch(data: &ImageBytes, fonts: &FontSet) -> Result<DecodedImage, String> {
    svg::decode_svg(data, fonts)
}

#[cfg(not(feature = "svg"))]
fn decode_svg_dispatch(_data: &ImageBytes, _fonts: &FontSet) -> Result<DecodedImage, String> {
    Err("SVG image assets are unsupported because the `svg` feature is disabled".to_owned())
}

pub(super) fn decode_png(data: &ImageBytes) -> Result<DecodedImage, String> {
    let bytes = data.as_ref();
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder
        .read_info()
        .map_err(|err| format!("invalid PNG header: {err}"))?;

    let width = reader.info().width;
    let height = reader.info().height;
    if width == 0 || height == 0 {
        return Err("PNG has zero width or height".to_owned());
    }

    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG image dimensions overflow buffer size".to_owned())?;
    if buf_size > MAX_RASTER_DECODE_BYTES {
        return Err(format!(
            "PNG decoded buffer size ({buf_size} bytes) exceeds limit"
        ));
    }

    let mut frame_buf = vec![0_u8; buf_size];
    reader
        .next_frame(&mut frame_buf)
        .map_err(|err| format!("corrupt or truncated PNG body: {err}"))?;

    let image = krilla::image::Image::from_png(krilla::Data::from(data.shared()), false)
        .map_err(|err| format!("failed to construct PDF PNG image: {err}"))?;

    Ok(DecodedImage {
        format: ImageFormat::Png,
        natural_width: f64::from(width),
        natural_height: f64::from(height),
        #[cfg(any(feature = "pptx", feature = "raster", test))]
        raw_bytes: data.clone(),
        payload: DecodedImagePayload::Raster {
            image,
            orientation: ExifOrientation::Normal,
        },
    })
}

/// Decodes PNG bytes normalizing 1/2/4/8/16-bit, indexed (+ `tRNS`), and gray-alpha inputs
/// to 8-bit `Gray8`, `Rgb8`, or `Rgba8` (`GrayscaleAlpha` expands `[g, a] -> [g, g, g, a]`).
#[cfg(any(feature = "raster", test))]
pub(crate) fn decode_png_pixels(bytes: &[u8]) -> Result<DecodedRasterPixels, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|err| format!("invalid PNG header: {err}"))?;

    let width = reader.info().width;
    let height = reader.info().height;
    if width == 0 || height == 0 {
        return Err("PNG has zero width or height".to_owned());
    }

    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG image dimensions overflow buffer size".to_owned())?;
    if buf_size > MAX_RASTER_DECODE_BYTES {
        return Err(format!(
            "PNG decoded buffer size ({buf_size} bytes) exceeds limit"
        ));
    }

    let mut frame_buf = vec![0_u8; buf_size];
    let output_info = reader
        .next_frame(&mut frame_buf)
        .map_err(|err| format!("corrupt or truncated PNG body: {err}"))?;
    let used_len = output_info.buffer_size();
    if used_len > frame_buf.len() {
        return Err("PNG output frame size exceeds allocated buffer".to_owned());
    }
    frame_buf.truncate(used_len);

    if output_info.bit_depth != png::BitDepth::Eight {
        return Err(format!(
            "PNG normalization produced unsupported bit depth: {:?}",
            output_info.bit_depth
        ));
    }

    let (format, pixels) = match output_info.color_type {
        png::ColorType::Grayscale => (DecodedPixelFormat::Gray8, frame_buf),
        png::ColorType::Rgb => (DecodedPixelFormat::Rgb8, frame_buf),
        png::ColorType::Rgba => (DecodedPixelFormat::Rgba8, frame_buf),
        png::ColorType::GrayscaleAlpha => {
            let pixel_count = usize::try_from(output_info.width)
                .ok()
                .and_then(|w| {
                    usize::try_from(output_info.height)
                        .ok()
                        .and_then(|h| w.checked_mul(h))
                })
                .ok_or_else(|| "PNG image dimensions overflow pixel count".to_owned())?;
            let expected_ga = pixel_count
                .checked_mul(2)
                .ok_or_else(|| "PNG grayscale-alpha buffer size overflow".to_owned())?;
            if frame_buf.len() != expected_ga {
                return Err(format!(
                    "PNG grayscale-alpha buffer length ({}) does not match {}x{}x2",
                    frame_buf.len(),
                    output_info.width,
                    output_info.height
                ));
            }
            let expanded_len = pixel_count
                .checked_mul(4)
                .ok_or_else(|| "PNG RGBA8 buffer size overflow".to_owned())?;
            if expanded_len > MAX_RASTER_DECODE_BYTES {
                return Err(format!(
                    "PNG expanded RGBA8 buffer size ({expanded_len} bytes) exceeds limit"
                ));
            }
            let mut rgba = Vec::with_capacity(expanded_len);
            for &[g, a] in frame_buf.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[g, g, g, a]);
            }
            (DecodedPixelFormat::Rgba8, rgba)
        }
        png::ColorType::Indexed => {
            return Err("PNG normalization left unsupported indexed color type".to_owned());
        }
    };

    Ok(DecodedRasterPixels {
        width: output_info.width,
        height: output_info.height,
        format,
        pixels,
        orientation: ExifOrientation::Normal,
    })
}

fn decode_jpeg_core(
    bytes: &[u8],
) -> Result<(u32, u32, ExifOrientation, ColorSpace, Vec<u8>), String> {
    validate_jpeg_framing(bytes)?;

    let options = DecoderOptions::default()
        .set_strict_mode(true)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(Cursor::new(bytes), options);
    decoder
        .decode_headers()
        .map_err(|err| format!("invalid JPEG header: {err}"))?;

    let Some((raw_w, raw_h)) = decoder.dimensions() else {
        return Err("JPEG missing dimensions".to_owned());
    };
    if raw_w == 0 || raw_h == 0 {
        return Err("JPEG has zero width or height".to_owned());
    }
    let width = u32::try_from(raw_w).map_err(|_| "JPEG width exceeds u32".to_owned())?;
    let height = u32::try_from(raw_h).map_err(|_| "JPEG height exceeds u32".to_owned())?;

    let input_cs = decoder
        .input_colorspace()
        .ok_or_else(|| "JPEG missing color space".to_owned())?;
    let out_cs = match input_cs {
        ColorSpace::Luma => ColorSpace::Luma,
        ColorSpace::YCbCr | ColorSpace::RGB | ColorSpace::CMYK | ColorSpace::YCCK => {
            ColorSpace::RGB
        }
        other => {
            return Err(format!("unsupported JPEG color space: {other:?}"));
        }
    };
    let next_opts = decoder.options().jpeg_set_out_colorspace(out_cs);
    decoder.set_options(next_opts);

    let buf_size = decoder
        .output_buffer_size()
        .ok_or_else(|| "JPEG image dimensions overflow buffer size".to_owned())?;
    if buf_size > MAX_RASTER_DECODE_BYTES {
        return Err(format!(
            "JPEG decoded buffer size ({buf_size} bytes) exceeds limit"
        ));
    }

    let mut pixels = vec![0_u8; buf_size];
    decoder
        .decode_into(&mut pixels)
        .map_err(|err| format!("corrupt or truncated JPEG scan: {err}"))?;

    let orientation = decoder
        .exif()
        .map_or(ExifOrientation::Normal, |exif| parse_tiff_orientation(exif));

    Ok((width, height, orientation, out_cs, pixels))
}

#[cfg(any(feature = "pptx", feature = "raster", test))]
pub(crate) fn decode_jpeg_pixels(bytes: &[u8]) -> Result<DecodedRasterPixels, String> {
    let (width, height, orientation, out_cs, pixels) = decode_jpeg_core(bytes)?;
    let format = match out_cs {
        ColorSpace::Luma => DecodedPixelFormat::Gray8,
        ColorSpace::RGB => DecodedPixelFormat::Rgb8,
        other => {
            return Err(format!("unexpected decoded JPEG color space: {other:?}"));
        }
    };
    Ok(DecodedRasterPixels {
        width,
        height,
        format,
        pixels,
        orientation,
    })
}

pub(super) fn decode_jpeg(data: &ImageBytes) -> Result<DecodedImage, String> {
    let (raw_w, raw_h, orientation, _out_cs, _pixels) = decode_jpeg_core(data.as_ref())?;

    let image = krilla::image::Image::from_jpeg(krilla::Data::from(data.shared()), false)
        .map_err(|err| format!("failed to construct PDF JPEG image: {err}"))?;

    let (natural_width, natural_height) = if orientation.swaps_axes() {
        (f64::from(raw_h), f64::from(raw_w))
    } else {
        (f64::from(raw_w), f64::from(raw_h))
    };

    Ok(DecodedImage {
        format: ImageFormat::Jpeg,
        natural_width,
        natural_height,
        #[cfg(any(feature = "pptx", feature = "raster", test))]
        raw_bytes: data.clone(),
        payload: DecodedImagePayload::Raster { image, orientation },
    })
}

/// Validates ITU-T T.81 JPEG marker framing so truncated single-MCU scans missing EOI (`FF D9`)
/// fail fast instead of being silently zero-padded by `zune-jpeg`.
fn validate_jpeg_framing(bytes: &[u8]) -> Result<(), String> {
    if bytes.get(0..2) != Some(&[0xFF, 0xD8]) {
        return Err("JPEG missing SOI marker".to_owned());
    }
    let mut pos = 2_usize;
    let mut seen_sos = false;

    loop {
        if bytes.get(pos) != Some(&0xFF) {
            return Err(if pos >= bytes.len() {
                "truncated JPEG stream: unexpected end of data".to_owned()
            } else {
                "corrupt JPEG stream: expected marker prefix 0xFF".to_owned()
            });
        }
        while bytes.get(pos) == Some(&0xFF) {
            pos += 1;
        }
        let Some(&marker) = bytes.get(pos) else {
            return Err("truncated JPEG stream: unexpected end of data".to_owned());
        };
        pos += 1;

        match marker {
            0x00 => {
                return Err("corrupt JPEG stream: unexpected stuffed zero byte".to_owned());
            }
            0xD9 => {
                if seen_sos {
                    return Ok(());
                }
                return Err("corrupt JPEG stream: EOI encountered before scan data".to_owned());
            }
            0xD8 | 0x01 | 0xD0..=0xD7 => {
                // Standalone zero-length marker.
            }
            _ => {
                let Some(len_end) = pos.checked_add(2) else {
                    return Err("JPEG marker segment length offset overflow".to_owned());
                };
                let Some(&[b0, b1]) = bytes.get(pos..len_end) else {
                    return Err("truncated JPEG marker segment length".to_owned());
                };
                let seg_len = usize::from(u16::from_be_bytes([b0, b1]));
                if seg_len < 2 {
                    return Err(format!("invalid JPEG marker segment length ({seg_len})"));
                }
                let Some(seg_end) = pos.checked_add(seg_len) else {
                    return Err("JPEG marker segment length overflow".to_owned());
                };
                if seg_end > bytes.len() {
                    return Err("truncated JPEG marker segment".to_owned());
                }
                pos = seg_end;

                if marker == 0xDA {
                    seen_sos = true;
                    // Scan entropy-coded bytes until a real (non-stuffed, non-RST) marker.
                    loop {
                        let Some(&b) = bytes.get(pos) else {
                            return Err("truncated JPEG scan: missing EOI marker".to_owned());
                        };
                        pos += 1;
                        if b != 0xFF {
                            continue;
                        }
                        while bytes.get(pos) == Some(&0xFF) {
                            pos += 1;
                        }
                        let Some(&next) = bytes.get(pos) else {
                            return Err("truncated JPEG scan: missing EOI marker".to_owned());
                        };
                        match next {
                            0x00 | 0xD0..=0xD7 => {
                                pos += 1;
                            }
                            0xD9 => return Ok(()),
                            _ => {
                                // Back up so the outer loop parses this inter-scan marker.
                                pos -= 1;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TiffEndian {
    Little,
    Big,
}

impl TiffEndian {
    fn read_u16(self, bytes: [u8; 2]) -> u16 {
        match self {
            Self::Little => u16::from_le_bytes(bytes),
            Self::Big => u16::from_be_bytes(bytes),
        }
    }

    fn read_u32(self, bytes: [u8; 4]) -> u32 {
        match self {
            Self::Little => u32::from_le_bytes(bytes),
            Self::Big => u32::from_be_bytes(bytes),
        }
    }
}

/// Parses TIFF IFD0 orientation tag `0x0112` (`SHORT`, count `1`) from raw EXIF TIFF bytes.
///
/// Absent, malformed, or out-of-range orientation entries default safely to `ExifOrientation::Normal`.
pub(crate) fn parse_tiff_orientation(tiff: &[u8]) -> ExifOrientation {
    let endian = match tiff.get(0..2) {
        Some(b"II") => TiffEndian::Little,
        Some(b"MM") => TiffEndian::Big,
        _ => return ExifOrientation::Normal,
    };

    let Some(&[m0, m1]) = tiff.get(2..4) else {
        return ExifOrientation::Normal;
    };
    if endian.read_u16([m0, m1]) != 42 {
        return ExifOrientation::Normal;
    }

    let Some(&[o0, o1, o2, o3]) = tiff.get(4..8) else {
        return ExifOrientation::Normal;
    };
    let Ok(ifd_offset) = usize::try_from(endian.read_u32([o0, o1, o2, o3])) else {
        return ExifOrientation::Normal;
    };
    if ifd_offset < 8 {
        return ExifOrientation::Normal;
    }

    let Some(count_end) = ifd_offset.checked_add(2) else {
        return ExifOrientation::Normal;
    };
    let Some(&[c0, c1]) = tiff.get(ifd_offset..count_end) else {
        return ExifOrientation::Normal;
    };
    let entry_count = usize::from(endian.read_u16([c0, c1]));

    for idx in 0..entry_count {
        let Some(entry_rel) = idx.checked_mul(12) else {
            break;
        };
        let Some(entry_start) = count_end.checked_add(entry_rel) else {
            break;
        };
        let Some(entry_end) = entry_start.checked_add(12) else {
            break;
        };
        let Some(&[t0, t1, f0, f1, n0, n1, n2, n3, v0, v1, _, _]) =
            tiff.get(entry_start..entry_end)
        else {
            break;
        };

        let tag = endian.read_u16([t0, t1]);
        if tag != 0x0112 {
            continue;
        }
        let field_type = endian.read_u16([f0, f1]);
        let count = endian.read_u32([n0, n1, n2, n3]);
        if field_type != 3 || count != 1 {
            return ExifOrientation::Normal;
        }
        let raw_val = endian.read_u16([v0, v1]);
        return ExifOrientation::from_tag(raw_val).unwrap_or(ExifOrientation::Normal);
    }

    ExifOrientation::Normal
}

fn decode_webp_core(bytes: &[u8]) -> Result<(u32, u32, bool, Vec<u8>), String> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes))
        .map_err(|err| format!("invalid WebP header: {err}"))?;

    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 {
        return Err("WebP has zero width or height".to_owned());
    }

    let buf_size = decoder
        .output_buffer_size()
        .ok_or_else(|| "WebP image dimensions overflow buffer size".to_owned())?;
    if buf_size > MAX_RASTER_DECODE_BYTES {
        return Err(format!(
            "WebP decoded buffer size ({buf_size} bytes) exceeds limit"
        ));
    }

    let has_alpha = decoder.has_alpha();
    let mut pixels = vec![0_u8; buf_size];
    decoder
        .read_image(&mut pixels)
        .map_err(|err| format!("corrupt or truncated WebP body: {err}"))?;

    Ok((width, height, has_alpha, pixels))
}

#[cfg(any(feature = "pptx", feature = "raster", test))]
pub(crate) fn decode_webp_pixels(bytes: &[u8]) -> Result<DecodedRasterPixels, String> {
    let (width, height, has_alpha, pixels) = decode_webp_core(bytes)?;
    let format = if has_alpha {
        DecodedPixelFormat::Rgba8
    } else {
        DecodedPixelFormat::Rgb8
    };
    Ok(DecodedRasterPixels {
        width,
        height,
        format,
        pixels,
        orientation: ExifOrientation::Normal,
    })
}

pub(super) fn decode_webp(data: &ImageBytes) -> Result<DecodedImage, String> {
    let (width, height, _has_alpha, _pixels) = decode_webp_core(data.as_ref())?;

    let image = krilla::image::Image::from_webp(krilla::Data::from(data.shared()), false)
        .map_err(|err| format!("failed to construct PDF WebP image: {err}"))?;

    Ok(DecodedImage {
        format: ImageFormat::Webp,
        natural_width: f64::from(width),
        natural_height: f64::from(height),
        #[cfg(any(feature = "pptx", feature = "raster", test))]
        raw_bytes: data.clone(),
        payload: DecodedImagePayload::Raster {
            image,
            orientation: ExifOrientation::Normal,
        },
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::fonts::FontSet;
    use crate::images::{
        DecodedImagePayload, DecodedPixelFormat, ExifOrientation, ImageAssets, ImageBytes,
        ImageFormat, decode_image, decode_jpeg_pixels, decode_png_pixels, decode_webp_pixels,
        detect_image_format, parse_tiff_orientation,
    };
    use crate::test_support::image_fixtures::{
        JpegColorMode, TiffByteOrder, make_asymmetric_jpeg, make_gif89a_bytes, make_jpeg,
        make_jpeg_with_app1_exif, make_jpeg_with_orientation, make_png_rgb, make_svgz,
        make_tiff_orientation_payload, make_webp_rgb, make_webp_rgba,
    };

    #[test]
    fn image_assets_store_and_query_lazily_without_parsing() {
        let mut assets = ImageAssets::new();
        assert!(assets.is_empty());
        assert_eq!(assets.len(), 0);
        assert!(!assets.contains_key("bad"));
        assert_eq!(assets.get("bad"), None);

        let static_bytes: ImageBytes = (&b"not-an-image"[..]).into();
        let vec_bytes: ImageBytes = vec![1_u8, 2, 3].into();
        let arc_bytes: ImageBytes = Arc::<[u8]>::from(&[4_u8, 5, 6, 7][..]).into();

        assert!(format!("{static_bytes:?}").contains("len: 12"));
        assert!(assets.insert("first", static_bytes).is_none());
        assert!(assets.insert("second", vec_bytes).is_none());
        assert!(assets.insert("third", arc_bytes).is_none());

        assert_eq!(assets.len(), 3);
        assert!(!assets.is_empty());
        assert!(assets.contains_key("first"));
        assert_eq!(assets.get("first"), Some(b"not-an-image".as_slice()));
        assert_eq!(assets.get("second"), Some([1_u8, 2, 3].as_slice()));
        assert_eq!(assets.get("third"), Some([4_u8, 5, 6, 7].as_slice()));
        let keys: Vec<&str> = assets.keys().collect();
        assert_eq!(keys, vec!["first", "second", "third"]);

        let replaced = assets.insert("second", vec![9_u8]).unwrap();
        assert_eq!(replaced.as_ref(), &[1, 2, 3]);
        assert_eq!(assets.get("second"), Some([9_u8].as_slice()));
    }

    #[test]
    fn magic_byte_detection_covers_all_formats_and_svg_prefixes() {
        assert_eq!(
            detect_image_format(&make_png_rgb(2, 2)),
            Some(ImageFormat::Png)
        );
        assert_eq!(
            detect_image_format(&make_jpeg(4, 2)),
            Some(ImageFormat::Jpeg)
        );
        assert_eq!(
            detect_image_format(&make_webp_rgb(4, 2)),
            Some(ImageFormat::Webp)
        );
        assert_eq!(
            detect_image_format(&make_svgz(r#"<svg width="10" height="10"/>"#)),
            Some(ImageFormat::Svg)
        );
        for svg_prefix in [
            b"<svg width=\"10\" height=\"10\"/>".as_slice(),
            b"\xEF\xBB\xBF  \n\t<svg width=\"10\" height=\"10\"/>".as_slice(),
            b"<?xml version=\"1.0\"?><svg width=\"10\" height=\"10\"/>".as_slice(),
            b"<!-- comment --><svg width=\"10\" height=\"10\"/>".as_slice(),
            b"<!DOCTYPE svg><svg width=\"10\" height=\"10\"/>".as_slice(),
            b"<!doctype svg><svg width=\"10\" height=\"10\"/>".as_slice(),
        ] {
            assert_eq!(detect_image_format(svg_prefix), Some(ImageFormat::Svg));
        }

        assert_eq!(detect_image_format(b""), None);
        assert_eq!(detect_image_format(&make_gif89a_bytes()), None);
        assert_eq!(detect_image_format(b"RIFF\x00\x00\x00\x00WAVE"), None);
        assert_eq!(detect_image_format(b"random bytes"), None);
    }

    #[test]
    fn decode_raster_formats_validate_full_bodies_and_reject_corruption() {
        let fonts = FontSet::new();

        // Valid PNG, JPEG, WebP succeed with exact natural dimensions.
        let png_decoded = decode_image(&make_png_rgb(6, 3).into(), &fonts).unwrap();
        assert_eq!(png_decoded.format, ImageFormat::Png);
        assert_eq!(png_decoded.natural_width, 6.0);
        assert_eq!(png_decoded.natural_height, 3.0);

        let jpeg_decoded = decode_image(&make_jpeg(4, 2).into(), &fonts).unwrap();
        assert_eq!(jpeg_decoded.format, ImageFormat::Jpeg);
        assert_eq!(jpeg_decoded.natural_width, 4.0);
        assert_eq!(jpeg_decoded.natural_height, 2.0);
        assert!(matches!(
            jpeg_decoded.payload,
            DecodedImagePayload::Raster {
                orientation: ExifOrientation::Normal,
                ..
            }
        ));

        let webp_decoded = decode_image(&make_webp_rgb(5, 3).into(), &fonts).unwrap();
        assert_eq!(webp_decoded.format, ImageFormat::Webp);
        assert_eq!(webp_decoded.natural_width, 5.0);
        assert_eq!(webp_decoded.natural_height, 3.0);

        // Empty and GIF rejected.
        assert!(
            decode_image(&Vec::new().into(), &fonts)
                .unwrap_err()
                .contains("empty")
        );
        assert!(
            decode_image(&make_gif89a_bytes().into(), &fonts)
                .unwrap_err()
                .contains("GIF")
        );

        // Truncated PNG (valid IHDR accepted by png::Decoder::read_info + truncated IDAT body).
        let valid_png = make_png_rgb(8, 8);
        let truncated_png = valid_png[..valid_png.len() - 16].to_vec();
        assert!(
            png::Decoder::new(std::io::Cursor::new(&truncated_png))
                .read_info()
                .is_ok(),
            "body-truncated PNG fixture must pass header parsing to exercise next_frame()"
        );
        let png_body_err = decode_image(&truncated_png.into(), &fonts).unwrap_err();
        assert!(
            png_body_err.contains("corrupt or truncated PNG body"),
            "expected eager PNG body failure, got: {png_body_err}"
        );

        // Truncated JPEG (valid headers accepted by zune_jpeg::decode_headers + missing EOI).
        let valid_jpeg = make_jpeg(4, 2);
        let truncated_jpeg = valid_jpeg[..valid_jpeg.len() - 3].to_vec();
        assert!(
            zune_jpeg::JpegDecoder::new(std::io::Cursor::new(&truncated_jpeg))
                .decode_headers()
                .is_ok(),
            "truncated JPEG fixture must pass header parsing"
        );
        let jpeg_eoi_err = decode_image(&truncated_jpeg.into(), &fonts).unwrap_err();
        assert!(
            jpeg_eoi_err.contains("missing EOI marker"),
            "expected JPEG framing EOI failure, got: {jpeg_eoi_err}"
        );

        // Corrupt JPEG scan body with valid framing + EOI (passes framing + header parsing;
        // caught by strict zune-jpeg Huffman scan decode).
        let mut corrupt_scan_with_eoi = make_jpeg(16, 16);
        let scan_byte_idx = corrupt_scan_with_eoi.len() - 3;
        corrupt_scan_with_eoi[scan_byte_idx] = 0xFE;
        assert!(
            super::validate_jpeg_framing(&corrupt_scan_with_eoi).is_ok(),
            "framing must pass so strict zune-jpeg scan validation is exercised"
        );
        assert!(
            zune_jpeg::JpegDecoder::new(std::io::Cursor::new(&corrupt_scan_with_eoi))
                .decode_headers()
                .is_ok()
        );
        let jpeg_scan_err = decode_image(&corrupt_scan_with_eoi.into(), &fonts).unwrap_err();
        assert!(
            jpeg_scan_err.contains("corrupt or truncated JPEG scan"),
            "expected strict JPEG scan decode failure, got: {jpeg_scan_err}"
        );

        // Stray non-0xFF byte between JPEG markers (after first segment so FF D8 FF magic holds)
        // fails framing validation.
        let mut stray_byte_jpeg = valid_jpeg.clone();
        let first_seg_len = usize::from(u16::from_be_bytes([valid_jpeg[4], valid_jpeg[5]]));
        stray_byte_jpeg.insert(4 + first_seg_len, 0x42);
        let stray_err = decode_image(&stray_byte_jpeg.into(), &fonts).unwrap_err();
        assert!(
            stray_err.contains("expected marker prefix 0xFF"),
            "expected framing marker prefix error, got: {stray_err}"
        );

        // Truncated WebP header fails fast.
        let valid_webp = make_webp_rgb(32, 32);
        let truncated_webp_header = valid_webp[..16].to_vec();
        assert!(decode_image(&truncated_webp_header.into(), &fonts).is_err());

        // Truncated WebP body (valid RIFF/WEBP + VP8L header accepted by WebPDecoder::new,
        // truncated payload rejected during eager full-body read_image).
        let truncated_webp_body = valid_webp[..valid_webp.len() - 4].to_vec();
        assert!(
            image_webp::WebPDecoder::new(std::io::Cursor::new(&truncated_webp_body)).is_ok(),
            "body-truncated WebP fixture must pass header parsing to exercise read_image()"
        );
        let webp_body_err = decode_image(&truncated_webp_body.into(), &fonts).unwrap_err();
        assert!(
            webp_body_err.contains("corrupt or truncated WebP body"),
            "expected eager WebP body failure, got: {webp_body_err}"
        );
    }

    fn ieee_crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFF_u32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if (crc & 1) != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    #[test]
    fn decode_raster_formats_enforce_max_raster_decode_bytes_without_large_allocations() {
        let fonts = FontSet::new();

        // 1. Oversized PNG header (12000 x 12000 RGB = 432 MiB > 256 MiB) in tiny payload.
        let mut oversized_png = make_png_rgb(2, 2);
        oversized_png[16..20].copy_from_slice(&12_000_u32.to_be_bytes());
        oversized_png[20..24].copy_from_slice(&12_000_u32.to_be_bytes());
        let crc = ieee_crc32(&oversized_png[12..29]);
        oversized_png[29..33].copy_from_slice(&crc.to_be_bytes());
        let png_err = decode_image(&oversized_png.into(), &fonts).unwrap_err();
        assert!(
            png_err.contains("PNG decoded buffer size") && png_err.contains("exceeds limit"),
            "expected PNG MAX_RASTER_DECODE_BYTES error, got: {png_err}"
        );

        // 2. Oversized 3-component JPEG header (12000 x 12000 RGB output = 432 MiB > 256 MiB) in tiny payload.
        let mut oversized_jpeg =
            make_asymmetric_jpeg(JpegColorMode::YCbCr, TiffByteOrder::Little, 1);
        let sof0_pos = oversized_jpeg
            .windows(5)
            .position(|w| w == [0xFF, 0xC0, 0x00, 0x11, 0x08])
            .unwrap();
        oversized_jpeg[sof0_pos + 5..sof0_pos + 7].copy_from_slice(&12_000_u16.to_be_bytes());
        oversized_jpeg[sof0_pos + 7..sof0_pos + 9].copy_from_slice(&12_000_u16.to_be_bytes());
        let jpeg_err = decode_image(&oversized_jpeg.into(), &fonts).unwrap_err();
        assert!(
            jpeg_err.contains("JPEG decoded buffer size") && jpeg_err.contains("exceeds limit"),
            "expected JPEG MAX_RASTER_DECODE_BYTES error, got: {jpeg_err}"
        );

        // 3. Oversized WebP VP8L header (12000 x 12000 RGB = 432 MiB > 256 MiB) in tiny payload.
        let mut oversized_webp = make_webp_rgb(4, 4);
        assert_eq!(&oversized_webp[12..16], b"VP8L");
        assert_eq!(oversized_webp[20], 0x2F);
        let packed_dims: u32 = (12_000 - 1) | ((12_000 - 1) << 14);
        oversized_webp[21..25].copy_from_slice(&packed_dims.to_le_bytes());
        assert!(
            image_webp::WebPDecoder::new(std::io::Cursor::new(&oversized_webp)).is_ok(),
            "oversized WebP header must parse cleanly before hitting MAX_RASTER_DECODE_BYTES"
        );
        let webp_err = decode_image(&oversized_webp.into(), &fonts).unwrap_err();
        assert!(
            webp_err.contains("WebP decoded buffer size") && webp_err.contains("exceeds limit"),
            "expected WebP MAX_RASTER_DECODE_BYTES error, got: {webp_err}"
        );
    }

    #[test]
    fn jpeg_exif_orientation_parses_all_1_to_8_le_and_be_and_falls_back_on_malformed() {
        let fonts = FontSet::new();
        let expected = [
            (1_u16, ExifOrientation::Normal, false),
            (2, ExifOrientation::FlipH, false),
            (3, ExifOrientation::Rotate180, false),
            (4, ExifOrientation::FlipV, false),
            (5, ExifOrientation::Transpose, true),
            (6, ExifOrientation::Rotate90Cw, true),
            (7, ExifOrientation::Transverse, true),
            (8, ExifOrientation::Rotate270Cw, true),
        ];

        for endian in [TiffByteOrder::Little, TiffByteOrder::Big] {
            for (tag_val, expected_ori, swaps) in expected {
                let jpeg = make_jpeg_with_orientation(4, 2, endian, tag_val);
                let decoded = decode_image(&jpeg.into(), &fonts).unwrap();
                assert_eq!(decoded.format, ImageFormat::Jpeg);
                let (exp_w, exp_h) = if swaps { (2.0, 4.0) } else { (4.0, 2.0) };
                assert_eq!(
                    (decoded.natural_width, decoded.natural_height),
                    (exp_w, exp_h),
                    "orientation {tag_val} ({endian:?}) dimension mismatch"
                );
                assert!(matches!(
                    decoded.payload,
                    DecodedImagePayload::Raster { orientation, .. } if orientation == expected_ori
                ));
            }
        }

        // Absent, out-of-range, wrong type/count, bad magic, and truncated TIFF fallback to Normal.
        for malformed in [
            Vec::new(),
            b"XX\x2a\x00\x08\x00\x00\x00".to_vec(),
            b"II\x2b\x00\x08\x00\x00\x00".to_vec(),
            b"II\x2a\x00\x04\x00\x00\x00".to_vec(),
            b"II\x2a\x00\x99\x00\x00\x00".to_vec(),
            make_tiff_orientation_payload(TiffByteOrder::Little, 0),
            make_tiff_orientation_payload(TiffByteOrder::Big, 9),
            // Wrong TIFF field type (4 = LONG instead of 3 = SHORT)
            {
                let mut bad = make_tiff_orientation_payload(TiffByteOrder::Little, 6);
                bad[12] = 4;
                bad
            },
            // Wrong count (2 instead of 1)
            {
                let mut bad = make_tiff_orientation_payload(TiffByteOrder::Big, 6);
                bad[17] = 2;
                bad
            },
            // Truncated entry
            make_tiff_orientation_payload(TiffByteOrder::Little, 6)[..16].to_vec(),
        ] {
            assert_eq!(parse_tiff_orientation(&malformed), ExifOrientation::Normal);
            let jpeg = make_jpeg_with_app1_exif(4, 2, &malformed);
            let decoded = decode_image(&jpeg.into(), &fonts).unwrap();
            assert_eq!((decoded.natural_width, decoded.natural_height), (4.0, 2.0));
            assert!(matches!(
                decoded.payload,
                DecodedImagePayload::Raster {
                    orientation: ExifOrientation::Normal,
                    ..
                }
            ));
        }
    }

    #[test]
    fn svg_decode_respects_svg_feature_flag_and_rejects_malformed_svg() {
        let fonts = FontSet::new();
        let valid_svg =
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60"><rect width="120" height="60" fill="red"/></svg>"#;
        let valid_svgz = make_svgz(std::str::from_utf8(valid_svg).unwrap());

        #[cfg(feature = "svg")]
        {
            let decoded = decode_image(&valid_svg.as_slice().into(), &fonts).unwrap();
            assert_eq!(decoded.format, ImageFormat::Svg);
            assert_eq!(
                (decoded.natural_width, decoded.natural_height),
                (120.0, 60.0)
            );
            assert!(matches!(
                decoded.payload,
                DecodedImagePayload::Svg {
                    has_visible_content: true,
                    content_bbox: [0.0, 0.0, 120.0, 60.0],
                    ..
                }
            ));

            let decoded_gz = decode_image(&valid_svgz.into(), &fonts).unwrap();
            assert_eq!(decoded_gz.format, ImageFormat::Svg);
            assert_eq!(
                (decoded_gz.natural_width, decoded_gz.natural_height),
                (120.0, 60.0)
            );

            // Malformed SVG fails fast.
            assert!(decode_image(&b"<svg><unclosed>".as_slice().into(), &fonts).is_err());

            // Test equality distinguishes SVG trees bound against different FontSets.
            let mut other_fonts = FontSet::new();
            other_fonts
                .register(f10_fonts::DEFAULT_LATIN_FONTS[0].bytes)
                .unwrap();
            let decoded_other = decode_image(&valid_svg.as_slice().into(), &other_fonts).unwrap();
            assert_ne!(
                decoded, decoded_other,
                "SVG decoded with different FontSets must not spuriously compare equal"
            );
        }

        #[cfg(not(feature = "svg"))]
        {
            let err = decode_image(&valid_svg.as_slice().into(), &fonts).unwrap_err();
            assert!(
                err.contains("disabled"),
                "expected disabled-SVG reason, got: {err}"
            );
            let err_gz = decode_image(&valid_svgz.into(), &fonts).unwrap_err();
            assert!(
                err_gz.contains("disabled"),
                "expected disabled-SVG reason for SVGZ, got: {err_gz}"
            );
        }
    }

    #[cfg(feature = "svg")]
    #[test]
    fn svg_embedded_data_uris_eagerly_validate_bodies_and_reject_unsupported_media() {
        use crate::test_support::image_fixtures::encode_base64;

        let fonts = FontSet::new();
        let valid_png = make_png_rgb(8, 8);
        let trunc_png = valid_png[..valid_png.len() - 16].to_vec();
        let valid_jpeg = make_jpeg(4, 2);
        let trunc_jpeg = valid_jpeg[..valid_jpeg.len() - 3].to_vec();
        let valid_webp = make_webp_rgb(32, 32);
        let trunc_webp = valid_webp[..valid_webp.len() - 4].to_vec();
        let gif = make_gif89a_bytes();
        let valid_inner_svg =
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="blue"/></svg>"##;

        let wrap_data_uri = |mime: &str, payload: &[u8]| -> Vec<u8> {
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:{mime};base64,{}"/></svg>"##,
                encode_base64(payload)
            )
            .into_bytes()
        };

        // Accepted branches: PNG, JPEG, JPG, WebP, valid nested SVG, and text/plain sniffing PNG & SVG.
        for (label, svg_bytes) in [
            ("png", wrap_data_uri("image/png", &valid_png)),
            ("jpeg", wrap_data_uri("image/jpeg", &valid_jpeg)),
            ("jpg", wrap_data_uri("image/jpg", &valid_jpeg)),
            ("webp", wrap_data_uri("image/webp", &valid_webp)),
            (
                "nested_svg",
                wrap_data_uri("image/svg+xml", valid_inner_svg),
            ),
            ("text_plain_png", wrap_data_uri("text/plain", &valid_png)),
            (
                "text_plain_svg",
                wrap_data_uri("text/plain", valid_inner_svg),
            ),
        ] {
            let decoded = decode_image(&svg_bytes.into(), &fonts).unwrap_or_else(|e| {
                panic!("expected embedded SVG data URI {label} to succeed, got: {e}")
            });
            assert_eq!(decoded.format, ImageFormat::Svg);
        }

        // Empty data: URI payload fails fast.
        let empty_err = decode_image(&wrap_data_uri("image/png", &[]).into(), &fonts).unwrap_err();
        assert!(
            empty_err.contains("empty"),
            "expected empty data URI error, got: {empty_err}"
        );

        // Truncated PNG, JPEG, JPG, and WebP data URIs fail fast.
        let png_err =
            decode_image(&wrap_data_uri("image/png", &trunc_png).into(), &fonts).unwrap_err();
        assert!(
            png_err.contains("data:image/png"),
            "expected embedded PNG error, got: {png_err}"
        );
        let jpeg_err =
            decode_image(&wrap_data_uri("image/jpeg", &trunc_jpeg).into(), &fonts).unwrap_err();
        assert!(
            jpeg_err.contains("data:image/jpeg"),
            "expected embedded JPEG error, got: {jpeg_err}"
        );
        let jpg_err =
            decode_image(&wrap_data_uri("image/jpg", &trunc_jpeg).into(), &fonts).unwrap_err();
        assert!(
            jpg_err.contains("data:image/jpeg"),
            "expected embedded JPG error, got: {jpg_err}"
        );
        let webp_err =
            decode_image(&wrap_data_uri("image/webp", &trunc_webp).into(), &fonts).unwrap_err();
        assert!(
            webp_err.contains("data:image/webp"),
            "expected embedded WebP error, got: {webp_err}"
        );

        // Unsupported image/gif and text/plain with GIF or unrecognized bytes fail fast.
        let gif_err = decode_image(&wrap_data_uri("image/gif", &gif).into(), &fonts).unwrap_err();
        assert!(
            gif_err.contains("image/gif"),
            "expected unsupported GIF data URI error, got: {gif_err}"
        );
        let text_gif_err =
            decode_image(&wrap_data_uri("text/plain", &gif).into(), &fonts).unwrap_err();
        assert!(
            text_gif_err.contains("data:text/plain"),
            "expected text/plain GIF rejection, got: {text_gif_err}"
        );
        let text_unknown_err = decode_image(
            &wrap_data_uri("text/plain", b"plain text garbage").into(),
            &fonts,
        )
        .unwrap_err();
        assert!(
            text_unknown_err.contains("data:text/plain"),
            "expected text/plain unrecognized rejection, got: {text_unknown_err}"
        );

        // Malformed nested SVG fails fast.
        let malformed_nested_err = decode_image(
            &wrap_data_uri("image/svg+xml", b"<svg><broken").into(),
            &fonts,
        )
        .unwrap_err();
        assert!(
            malformed_nested_err.contains("data:image/svg+xml"),
            "expected malformed nested SVG error, got: {malformed_nested_err}"
        );

        // Oversized and undersized nested data:image/svg+xml fail fast in Pass 2 without panicking.
        let huge_nested_svg =
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="1e38" height="1e38"><rect width="10" height="10" fill="red"/></svg>"##;
        let huge_nested_err = decode_image(
            &wrap_data_uri("image/svg+xml", huge_nested_svg).into(),
            &fonts,
        )
        .unwrap_err();
        assert!(
            huge_nested_err.contains("outside allowed range"),
            "expected nested SVG dimension envelope error, got: {huge_nested_err}"
        );
        let tiny_nested_svg =
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="1e-20" height="1e-20"><rect width="10" height="10" fill="red"/></svg>"##;
        let tiny_nested_err = decode_image(
            &wrap_data_uri("image/svg+xml", tiny_nested_svg).into(),
            &fonts,
        )
        .unwrap_err();
        assert!(
            tiny_nested_err.contains("outside allowed range"),
            "expected nested SVG min extent error, got: {tiny_nested_err}"
        );

        // Nested data:image/svg+xml containing truncated-IDAT data:image/png fails fast.
        let inner_svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><image width="20" height="20" href="data:image/png;base64,{}"/></svg>"##,
            encode_base64(&trunc_png)
        );
        let nested_err = decode_image(
            &wrap_data_uri("image/svg+xml", inner_svg.as_bytes()).into(),
            &fonts,
        )
        .unwrap_err();
        assert!(
            nested_err.contains("data:image/png"),
            "expected nested embedded PNG error, got: {nested_err}"
        );
    }

    #[cfg(feature = "svg")]
    #[test]
    fn svg_pass2_rejects_filters_and_extreme_geometry_and_accepts_scaled_patterns() {
        use crate::test_support::image_fixtures::encode_base64;

        let fonts = FontSet::new();
        let nested_wide_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="1e15" height="10" fill="red"/></svg>"##;
        let nested_wide_b64 = encode_base64(nested_wide_svg.as_bytes());
        let nested_in_normal_outer = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><image width="10" height="10" href="data:image/svg+xml;base64,{nested_wide_b64}"/></svg>"##
        );

        // Intrinsic extreme vector geometry, transforms, and gradients fail fast in Pass 2.
        let rejected_svgs: Vec<(&str, String)> = vec![
            (
                "empty_huge_viewbox",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="1e38" height="1e38"></svg>"##
                    .to_owned(),
            ),
            (
                "tiny_viewbox_huge_rect",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="1e-20" height="1e-20"><rect width="1e30" height="1e30" fill="red"/></svg>"##
                    .to_owned(),
            ),
            (
                "wide_rect",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect x="0" y="0" width="1e38" height="10" fill="red"/></svg>"##
                    .to_owned(),
            ),
            (
                "symmetric_huge_rect",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect x="-1e38" y="-1e38" width="2e38" height="2e38" fill="red"/></svg>"##
                    .to_owned(),
            ),
            ("nested_wide_in_normal_outer", nested_in_normal_outer),
            (
                "simple_clip_path_scaled_envelope",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><clipPath id="c"><rect width="1e8" height="10"/></clipPath></defs><g transform="scale(100)" clip-path="url(#c)"><rect width="10" height="10" fill="red"/></g></svg>"##
                    .to_owned(),
            ),
            (
                "complex_evenodd_clip_path",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><clipPath id="c"><rect x="-2e38" y="0" width="10" height="10" clip-rule="evenodd"/><rect x="1e38" y="0" width="10" height="10" clip-rule="evenodd"/></clipPath></defs><g clip-path="url(#c)"><rect width="10" height="10" fill="red"/></g></svg>"##
                    .to_owned(),
            ),
            (
                "mask_extreme_rects",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><mask id="m"><rect x="-2e38" y="0" width="10" height="10" fill="white"/><rect x="1e38" y="0" width="10" height="10" fill="white"/></mask></defs><rect width="10" height="10" fill="red" mask="url(#m)"/></svg>"##
                    .to_owned(),
            ),
            (
                "pattern_extreme_rects",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs><pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><rect x="-2e38" y="0" width="10" height="10" fill="red"/><rect x="1e38" y="0" width="10" height="10" fill="blue"/></pattern></defs><rect width="10" height="10" fill="url(#p)"/></svg>"##
                    .to_owned(),
            ),
            (
                "repeating_linear_gradient_tiny_scale_bbox_overflow",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="10000" height="10000"><defs><linearGradient id="g" spreadMethod="repeat" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="10" y2="0" gradientTransform="scale(1e-6)"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="10000" height="10000" fill="url(#g)"/></svg>"##
                    .to_owned(),
            ),
            (
                "repeating_linear_gradient_inv_tx_overflow",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><linearGradient id="g" spreadMethod="repeat" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="10" y2="0" gradientTransform="translate(1e5, 0) scale(1e-5)"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="100" height="100" fill="url(#g)"/></svg>"##
                    .to_owned(),
            ),
            (
                "reflecting_radial_gradient_inv_tx_overflow",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><radialGradient id="rg" spreadMethod="reflect" gradientUnits="userSpaceOnUse" cx="5" cy="5" r="5" gradientTransform="translate(1e5, 0) scale(1e-5)"><stop offset="0" stop-color="red"/><stop offset="1" stop-color="blue"/></radialGradient></defs><rect width="100" height="100" fill="url(#rg)"/></svg>"##
                    .to_owned(),
            ),
        ];

        for (name, svg) in rejected_svgs {
            assert!(
                decode_image(&svg.into_bytes().into(), &fonts).is_err(),
                "expected Pass 2 rejection for {name}"
            );
        }

        // All applied SVG `<filter>` elements (including normal blurs, drop shadows, shaders,
        // and filters nested inside patterns, masks, or embedded SVG data URIs) fail fast in Pass 2.
        let nested_filtered_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><filter id="f"><feGaussianBlur stdDeviation="2"/></filter></defs><rect width="20" height="20" fill="red" filter="url(#f)"/></svg>"##;
        let nested_filtered_b64 = encode_base64(nested_filtered_svg.as_bytes());
        let rejected_filter_svgs: Vec<(&str, String)> = vec![
            (
                "normal_gaussian_blur",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><filter id="f"><feGaussianBlur stdDeviation="3"/></filter></defs><rect x="20" y="20" width="60" height="60" fill="red" filter="url(#f)"/></svg>"##
                    .to_owned(),
            ),
            (
                "drop_shadow",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><filter id="f"><feDropShadow dx="2" dy="2" stdDeviation="2"/></filter></defs><rect x="20" y="20" width="60" height="60" fill="red" filter="url(#f)"/></svg>"##
                    .to_owned(),
            ),
            (
                "turbulence_and_seed_min",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><filter id="f"><feTurbulence baseFrequency="0.05" numOctaves="2" seed="-2147483648"/></filter></defs><rect x="20" y="20" width="60" height="60" fill="red" filter="url(#f)"/></svg>"##
                    .to_owned(),
            ),
            (
                "morphology",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><defs><filter id="f"><feMorphology operator="dilate" radius="2"/></filter></defs><rect x="20" y="20" width="60" height="60" fill="red" filter="url(#f)"/></svg>"##
                    .to_owned(),
            ),
            (
                "filter_inside_pattern",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><filter id="f"><feGaussianBlur stdDeviation="1"/></filter><pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="10" height="10" fill="red" filter="url(#f)"/></pattern></defs><rect width="40" height="40" fill="url(#p)"/></svg>"##
                    .to_owned(),
            ),
            (
                "filter_inside_mask",
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><filter id="f"><feGaussianBlur stdDeviation="1"/></filter><mask id="m"><rect width="40" height="40" fill="white" filter="url(#f)"/></mask></defs><rect width="40" height="40" fill="red" mask="url(#m)"/></svg>"##
                    .to_owned(),
            ),
            (
                "filter_inside_nested_svg_data_uri",
                format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><image width="40" height="40" href="data:image/svg+xml;base64,{nested_filtered_b64}"/></svg>"##
                ),
            ),
        ];

        for (name, svg) in rejected_filter_svgs {
            let err = decode_image(&svg.into_bytes().into(), &fonts).unwrap_err();
            assert!(
                err.contains("<filter>"),
                "expected unsupported `<filter>` error for {name}, got: {err}"
            );
        }

        // Unreferenced `<filter>` in `<defs>` is stripped by `usvg` and does not fail valid vector SVGs.
        let unused_filter_def = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><defs><filter id="unused"><feGaussianBlur stdDeviation="3"/></filter></defs><rect width="40" height="40" fill="#2563eb"/></svg>"##;
        assert!(decode_image(&unused_filter_def.as_slice().into(), &fonts).is_ok());

        // Valid scaled pattern passes Pass 2 cleanly.
        let scaled_pattern = br##"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><defs><pattern id="p" width="100000" height="100000" patternUnits="userSpaceOnUse" patternTransform="scale(0.00001)"><rect width="100000" height="100000" fill="red"/></pattern></defs><rect width="1" height="1" fill="url(#p)"/></svg>"##;
        assert!(decode_image(&scaled_pattern.as_slice().into(), &fonts).is_ok());
    }

    #[test]
    fn shared_jpeg_and_webp_pixel_decoders_route_colorspaces_and_retain_raw_bytes() {
        let fonts = FontSet::new();

        for mode in JpegColorMode::ALL {
            let expected_fmt = match mode {
                JpegColorMode::Grayscale => DecodedPixelFormat::Gray8,
                JpegColorMode::YCbCr
                | JpegColorMode::Rgb
                | JpegColorMode::Cmyk
                | JpegColorMode::Ycck => DecodedPixelFormat::Rgb8,
            };
            let bpp = match expected_fmt {
                DecodedPixelFormat::Gray8 => 1_usize,
                DecodedPixelFormat::Rgb8 => 3_usize,
                DecodedPixelFormat::Rgba8 => 4_usize,
            };
            let raw = make_asymmetric_jpeg(mode, TiffByteOrder::Big, 6);
            let decoded_img = decode_image(&raw.clone().into(), &fonts).unwrap();
            assert_eq!(decoded_img.format, ImageFormat::Jpeg);
            assert_eq!(decoded_img.raw_bytes.as_ref(), raw.as_slice());
            assert_eq!(
                (decoded_img.natural_width, decoded_img.natural_height),
                (16.0, 24.0),
                "orientation 6 swaps 24x16 -> 16x24 for {mode:?}"
            );

            let pixels = decode_jpeg_pixels(&raw).unwrap();
            assert_eq!((pixels.width, pixels.height), (24, 16));
            assert_eq!(pixels.format, expected_fmt, "format mismatch for {mode:?}");
            assert_eq!(pixels.orientation, ExifOrientation::Rotate90Cw);
            assert_eq!(pixels.pixels.len(), 24 * 16 * bpp);

            // Verify all 4 corners are pairwise distinct so EXIF orientations are uniquely falsifiable.
            let px = |x: usize, y: usize| -> &[u8] {
                let off = (y * 24 + x) * bpp;
                &pixels.pixels[off..off + bpp]
            };
            let corners = [px(0, 0), px(23, 0), px(0, 15), px(23, 15)];
            for i in 0..4 {
                for j in (i + 1)..4 {
                    assert_ne!(
                        corners[i], corners[j],
                        "corners {i} and {j} must be distinct for {mode:?}"
                    );
                }
            }
        }

        // WebP RGB -> Rgb8 and WebP RGBA -> Rgba8 with exact alpha preservation.
        let webp_rgb = make_webp_rgb(7, 5);
        let img_rgb = decode_image(&webp_rgb.clone().into(), &fonts).unwrap();
        assert_eq!(img_rgb.raw_bytes.as_ref(), webp_rgb.as_slice());
        let px_rgb = decode_webp_pixels(&webp_rgb).unwrap();
        assert_eq!((px_rgb.width, px_rgb.height), (7, 5));
        assert_eq!(px_rgb.format, DecodedPixelFormat::Rgb8);
        assert_eq!(px_rgb.orientation, ExifOrientation::Normal);
        assert_eq!(px_rgb.pixels.len(), 7 * 5 * 3);

        let webp_rgba = make_webp_rgba(6, 4);
        let img_rgba = decode_image(&webp_rgba.clone().into(), &fonts).unwrap();
        assert_eq!(img_rgba.raw_bytes.as_ref(), webp_rgba.as_slice());
        let px_rgba = decode_webp_pixels(&webp_rgba).unwrap();
        assert_eq!((px_rgba.width, px_rgba.height), (6, 4));
        assert_eq!(px_rgba.format, DecodedPixelFormat::Rgba8);
        assert_eq!(px_rgba.orientation, ExifOrientation::Normal);
        assert_eq!(px_rgba.pixels.len(), 6 * 4 * 4);
        assert_eq!(px_rgba.pixels[3], 0, "top-left pixel must be transparent");
        assert_eq!(
            px_rgba.pixels[px_rgba.pixels.len() - 1],
            255,
            "bottom-right pixel must be opaque"
        );
        assert!(
            px_rgba
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 0 && p[3] < 255),
            "RGBA WebP fixture must contain semi-transparent pixels"
        );

        // PNG raw_bytes retention.
        let png = make_png_rgb(5, 3);
        let img_png = decode_image(&png.clone().into(), &fonts).unwrap();
        assert_eq!(img_png.raw_bytes.as_ref(), png.as_slice());
    }

    #[test]
    fn decode_png_pixels_normalizes_all_color_types_trns_palette_and_16bit() {
        let encode_png = |width: u32,
                          height: u32,
                          color: png::ColorType,
                          depth: png::BitDepth,
                          palette: Option<&[u8]>,
                          trns: Option<&[u8]>,
                          data: &[u8]|
         -> Vec<u8> {
            let mut out = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut out, width, height);
                enc.set_color(color);
                enc.set_depth(depth);
                if let Some(p) = palette {
                    enc.set_palette(p);
                }
                if let Some(t) = trns {
                    enc.set_trns(t);
                }
                let mut writer = enc.write_header().unwrap();
                writer.write_image_data(data).unwrap();
            }
            out
        };

        // 1. 8-bit RGB
        let rgb_raw = encode_png(
            2,
            1,
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            None,
            None,
            &[10, 20, 30, 40, 50, 60],
        );
        let decoded = decode_png_pixels(&rgb_raw).unwrap();
        assert_eq!((decoded.width, decoded.height), (2, 1));
        assert_eq!(decoded.format, DecodedPixelFormat::Rgb8);
        assert_eq!(decoded.orientation, ExifOrientation::Normal);
        assert_eq!(decoded.pixels, vec![10, 20, 30, 40, 50, 60]);

        // 2. 8-bit RGBA
        let rgba_raw = encode_png(
            2,
            1,
            png::ColorType::Rgba,
            png::BitDepth::Eight,
            None,
            None,
            &[10, 20, 30, 128, 40, 50, 60, 255],
        );
        let decoded = decode_png_pixels(&rgba_raw).unwrap();
        assert_eq!(decoded.format, DecodedPixelFormat::Rgba8);
        assert_eq!(decoded.pixels, vec![10, 20, 30, 128, 40, 50, 60, 255]);

        // 3. 8-bit Grayscale
        let gray_raw = encode_png(
            2,
            1,
            png::ColorType::Grayscale,
            png::BitDepth::Eight,
            None,
            None,
            &[15, 240],
        );
        let decoded = decode_png_pixels(&gray_raw).unwrap();
        assert_eq!(decoded.format, DecodedPixelFormat::Gray8);
        assert_eq!(decoded.pixels, vec![15, 240]);

        // 4. 8-bit GrayscaleAlpha -> expanded [g, g, g, a] in Rgba8
        let ga_raw = encode_png(
            2,
            1,
            png::ColorType::GrayscaleAlpha,
            png::BitDepth::Eight,
            None,
            None,
            &[50, 100, 200, 255],
        );
        let decoded = decode_png_pixels(&ga_raw).unwrap();
        assert_eq!(decoded.format, DecodedPixelFormat::Rgba8);
        assert_eq!(decoded.pixels, vec![50, 50, 50, 100, 200, 200, 200, 255]);

        // 5. Grayscale + tRNS (expands to GrayscaleAlpha -> Rgba8)
        let gray_trns_raw = encode_png(
            2,
            1,
            png::ColorType::Grayscale,
            png::BitDepth::Eight,
            None,
            Some(&[0, 15]),
            &[15, 240],
        );
        let decoded = decode_png_pixels(&gray_trns_raw).unwrap();
        assert_eq!(decoded.format, DecodedPixelFormat::Rgba8);
        assert_eq!(decoded.pixels, vec![15, 15, 15, 0, 240, 240, 240, 255]);

        // 6. Indexed palette + tRNS (expands to Rgba8)
        let palette = [255, 0, 0, 0, 255, 0, 0, 0, 255];
        let trns = [64, 255];
        let idx_raw = encode_png(
            3,
            1,
            png::ColorType::Indexed,
            png::BitDepth::Eight,
            Some(&palette),
            Some(&trns),
            &[0, 1, 2],
        );
        let decoded = decode_png_pixels(&idx_raw).unwrap();
        assert_eq!(decoded.format, DecodedPixelFormat::Rgba8);
        assert_eq!(
            decoded.pixels,
            vec![255, 0, 0, 64, 0, 255, 0, 255, 0, 0, 255, 255]
        );

        // 7. 16-bit RGB -> stripped to 8-bit Rgb8 (high bytes kept)
        let rgb16_raw = encode_png(
            1,
            1,
            png::ColorType::Rgb,
            png::BitDepth::Sixteen,
            None,
            None,
            &[0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC],
        );
        let decoded = decode_png_pixels(&rgb16_raw).unwrap();
        assert_eq!(decoded.format, DecodedPixelFormat::Rgb8);
        assert_eq!(decoded.pixels, vec![0x12, 0x56, 0x9A]);

        // 8. 16-bit GrayscaleAlpha -> stripped + expanded to Rgba8
        let ga16_raw = encode_png(
            1,
            1,
            png::ColorType::GrayscaleAlpha,
            png::BitDepth::Sixteen,
            None,
            None,
            &[0xAB, 0x00, 0x7F, 0x00],
        );
        let decoded = decode_png_pixels(&ga16_raw).unwrap();
        assert_eq!(decoded.format, DecodedPixelFormat::Rgba8);
        assert_eq!(decoded.pixels, vec![0xAB, 0xAB, 0xAB, 0x7F]);
    }

    #[test]
    fn image_assets_iter_and_get_preserve_order_empty_bytes_and_clone_isolation() {
        let mut assets = ImageAssets::new();
        assert_eq!(assets.iter().len(), 0);
        assert!(assets.iter().next().is_none());
        assert_eq!(assets.get("missing"), None);

        assets.insert("hero", vec![1_u8, 2, 3]);
        assets.insert("empty", Vec::<u8>::new());
        assets.insert("", vec![9_u8]);
        assets.insert("__proto__", vec![4_u8, 5]);
        assets.insert("toString", vec![6_u8]);
        assets.insert("constructor", vec![7_u8, 8]);
        // Overwrite retains original insertion position at index 0.
        assets.insert("hero", vec![10_u8, 20]);

        let expected: Vec<(&str, &[u8])> = vec![
            ("hero", &[10_u8, 20]),
            ("empty", &[]),
            ("", &[9_u8]),
            ("__proto__", &[4_u8, 5]),
            ("toString", &[6_u8]),
            ("constructor", &[7_u8, 8]),
        ];
        assert_eq!(assets.iter().len(), expected.len());
        assert_eq!(assets.iter().collect::<Vec<_>>(), expected);
        for &(key, bytes) in &expected {
            assert_eq!(assets.get(key), Some(bytes));
        }
        assert_eq!(assets.get("missing"), None);

        // Clone remains isolated from subsequent overwrites and insertions.
        let snapshot = assets.clone();
        assets.insert("hero", vec![99_u8]);
        assets.insert("late", vec![42_u8]);

        assert_eq!(assets.len(), expected.len() + 1);
        assert_eq!(assets.get("hero"), Some(&[99_u8][..]));
        assert_eq!(assets.get("late"), Some(&[42_u8][..]));

        assert_eq!(snapshot.len(), expected.len());
        assert_eq!(snapshot.iter().len(), expected.len());
        assert_eq!(snapshot.iter().collect::<Vec<_>>(), expected);
        assert_eq!(snapshot.get("late"), None);
    }
}
