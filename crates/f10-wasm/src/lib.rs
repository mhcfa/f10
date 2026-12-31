//! WebAssembly (`wasm-bindgen`) bindings for `f10-core`.

mod bridge;
mod error;

use js_sys::{Array, Function, Object, Reflect, Symbol, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::{JsValue, wasm_bindgen};

use crate::bridge::{
    PixelSizePayload, format_number_value, format_signed_delta_value, parse_blob_index,
    parse_debug_pdf_options, parse_frame_state, parse_markdown_options, parse_markdown_view,
    parse_page_selector, parse_pptx_options, parse_raster_options, parse_transition_spec,
    serialize_json,
};
use crate::error::WasmErrorPayload;

fn get_own_accessor_getter(
    obj: &Object,
    key: &JsValue,
    param: &str,
) -> Result<Function, WasmErrorPayload> {
    let desc = Reflect::get_own_property_descriptor(obj, key)
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
    if !desc.is_object() {
        return Err(WasmErrorPayload::invalid_bytes_arg(param));
    }
    Reflect::get(&desc, &JsValue::from_str("get"))
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?
        .dyn_into::<Function>()
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))
}

fn copy_uint8_array(bytes: &Uint8Array, param: &str) -> Result<Vec<u8>, WasmErrorPayload> {
    let raw: &JsValue = bytes.as_ref();
    if !raw.is_object() {
        return Err(WasmErrorPayload::invalid_bytes_arg(param));
    }

    let probe = Uint8Array::new_with_length(0);
    let u8_proto = Reflect::get_prototype_of(probe.as_ref())
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
    let ta_proto = Reflect::get_prototype_of(u8_proto.as_ref())
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;

    let empty_args = Array::new();
    let tag_get = get_own_accessor_getter(&ta_proto, Symbol::to_string_tag().as_ref(), param)?;
    let tag = Reflect::apply(&tag_get, raw, &empty_args)
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
    if tag.as_string().as_deref() != Some("Uint8Array") {
        return Err(WasmErrorPayload::invalid_bytes_arg(param));
    }

    let byte_length_get =
        get_own_accessor_getter(&ta_proto, &JsValue::from_str("byteLength"), param)?;
    let byte_offset_get =
        get_own_accessor_getter(&ta_proto, &JsValue::from_str("byteOffset"), param)?;
    let buffer_get = get_own_accessor_getter(&ta_proto, &JsValue::from_str("buffer"), param)?;

    let byte_length_val = Reflect::apply(&byte_length_get, raw, &empty_args)
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
    let Some(byte_length) = byte_length_val.as_f64() else {
        return Err(WasmErrorPayload::invalid_bytes_arg(param));
    };
    if !byte_length.is_finite()
        || byte_length < 0.0
        || byte_length.fract() != 0.0
        || byte_length > f64::from(u32::MAX)
    {
        return Err(WasmErrorPayload::invalid_bytes_arg(param));
    }

    if byte_length == 0.0 {
        let set_desc = Reflect::get_own_property_descriptor(&ta_proto, &JsValue::from_str("set"))
            .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
        if !set_desc.is_object() {
            return Err(WasmErrorPayload::invalid_bytes_arg(param));
        }
        let ta_set = Reflect::get(&set_desc, &JsValue::from_str("value"))
            .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?
            .dyn_into::<Function>()
            .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
        let args = Array::of1(raw);
        Reflect::apply(&ta_set, probe.as_ref(), &args)
            .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
        return Ok(Vec::new());
    }

    let byte_offset_val = Reflect::apply(&byte_offset_get, raw, &empty_args)
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
    let buffer_val = Reflect::apply(&buffer_get, raw, &empty_args)
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;

    let u8_ctor = Reflect::get(u8_proto.as_ref(), &JsValue::from_str("constructor"))
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?
        .dyn_into::<Function>()
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
    let ctor_args = Array::of3(&buffer_val, &byte_offset_val, &byte_length_val);
    let clean = Reflect::construct(&u8_ctor, &ctor_args)
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?
        .dyn_into::<Uint8Array>()
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
    // If `clean` aliases WASM linear memory, copy into a standalone JS ArrayBuffer first so
    // `to_vec()` growing linear memory cannot detach `clean.buffer` and unwind across `&mut self`.
    let wasm_mem_buf = Reflect::get(&wasm_bindgen::memory(), &JsValue::from_str("buffer"))
        .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?;
    let clean = if Object::is(&buffer_val, &wasm_mem_buf) {
        let copy_args = Array::of1(clean.as_ref());
        Reflect::construct(&u8_ctor, &copy_args)
            .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?
            .dyn_into::<Uint8Array>()
            .map_err(|_| WasmErrorPayload::invalid_bytes_arg(param))?
    } else {
        clean
    };
    Ok(clean.to_vec())
}

/// Returns `true` when this WASM build includes the bundled Latin font set (`bundled-fonts` feature).
#[wasm_bindgen(js_name = hasBundledFonts)]
pub fn has_bundled_fonts() -> bool {
    cfg!(feature = "bundled-fonts")
}

/// Returns `true` when this WASM build supports SVG image assets (`svg` feature).
#[wasm_bindgen(js_name = hasSvgSupport)]
pub fn has_svg_support() -> bool {
    cfg!(feature = "svg")
}

/// Returns `true` when this WASM build supports PPTX emission (`pptx` feature).
#[wasm_bindgen(js_name = hasPptxSupport)]
pub fn has_pptx_support() -> bool {
    cfg!(feature = "pptx")
}

/// Returns `true` when this WASM build supports pure-Rust frame/PNG rasterization (`raster` feature).
#[wasm_bindgen(js_name = hasRasterSupport)]
pub fn has_raster_support() -> bool {
    cfg!(feature = "raster")
}

/// Formats a finite `f64` using `f10-core`'s canonical `ValueFormatSpec` syntax.
#[wasm_bindgen(js_name = formatNumber)]
pub fn format_number(value: f64, format: Option<String>) -> Result<String, JsValue> {
    format_number_value(value, format.as_deref()).map_err(WasmErrorPayload::into_js_error)
}

/// Formats a finite `f64` as a signed delta using `f10-core`'s canonical `ValueFormatSpec` syntax.
#[wasm_bindgen(js_name = formatSignedDelta)]
pub fn format_signed_delta(value: f64, format: Option<String>) -> Result<String, JsValue> {
    format_signed_delta_value(value, format.as_deref()).map_err(WasmErrorPayload::into_js_error)
}

/// Reusable, hermetic in-memory font registry with zero host OS font discovery.
#[wasm_bindgen]
pub struct FontSet {
    inner: f10_core::FontSet,
}

impl Default for FontSet {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl FontSet {
    /// Creates an empty hermetic `FontSet`.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: f10_core::FontSet::new(),
        }
    }

    /// Validates and atomically registers all static and variable faces contained in `bytes`.
    /// Returns JSON-serialized `FontFaceInfo[]` for newly registered faces.
    pub fn register(&mut self, bytes: &Uint8Array) -> Result<String, JsValue> {
        let raw = copy_uint8_array(bytes, "bytes").map_err(WasmErrorPayload::into_js_error)?;
        let added = self
            .inner
            .register(raw)
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())?;
        serialize_json(added, "font faces").map_err(WasmErrorPayload::into_js_error)
    }

    #[wasm_bindgen(js_name = blobCount)]
    pub fn blob_count(&self) -> usize {
        self.inner.blob_count()
    }

    /// Returns a standalone copy of the registered font blob at 0-based `index`, or `undefined` if out of bounds.
    #[wasm_bindgen(js_name = blobBytes)]
    pub fn blob_bytes(&self, index: f64) -> Result<Option<Vec<u8>>, JsValue> {
        let idx = parse_blob_index(index).map_err(WasmErrorPayload::into_js_error)?;
        Ok(self.inner.blob_at(idx).map(<[u8]>::to_vec))
    }

    #[wasm_bindgen(js_name = faceCount)]
    pub fn face_count(&self) -> usize {
        self.inner.face_count()
    }

    #[wasm_bindgen(js_name = hasFamily)]
    pub fn has_family(&self, name: &str) -> bool {
        self.inner.has_family(name)
    }

    #[wasm_bindgen(js_name = familyNames)]
    pub fn family_names(&self) -> Vec<String> {
        self.inner.family_names().map(str::to_owned).collect()
    }

    /// Returns JSON-serialized `FontFaceInfo[]` for all registered faces.
    pub fn faces(&self) -> Result<String, JsValue> {
        serialize_json(self.inner.faces(), "font faces").map_err(WasmErrorPayload::into_js_error)
    }
}

#[cfg(feature = "bundled-fonts")]
#[wasm_bindgen]
impl FontSet {
    /// Creates a `FontSet` preloaded with the bundled Latin variable faces (`Instrument Sans`, `JetBrains Mono`, `Newsreader`).
    #[wasm_bindgen(js_name = withBundledLatin)]
    pub fn with_bundled_latin() -> Result<FontSet, JsValue> {
        let inner = bridge::load_bundled_latin_fonts().map_err(WasmErrorPayload::into_js_error)?;
        Ok(Self { inner })
    }
}

/// Per-compile in-memory binary image asset bundle.
#[wasm_bindgen]
pub struct ImageAssets {
    inner: f10_core::ImageAssets,
}

impl Default for ImageAssets {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl ImageAssets {
    /// Creates an empty `ImageAssets` bundle.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: f10_core::ImageAssets::new(),
        }
    }

    /// Inserts raw image bytes for `key`, overwriting any previous entry.
    pub fn insert(&mut self, key: &str, bytes: &Uint8Array) -> Result<(), JsValue> {
        let raw = copy_uint8_array(bytes, "bytes").map_err(WasmErrorPayload::into_js_error)?;
        self.inner.insert(key, raw);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    #[wasm_bindgen(js_name = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    #[wasm_bindgen(js_name = containsKey)]
    pub fn contains_key(&self, key: &str) -> bool {
        self.inner.contains_key(key)
    }

    /// Returns a standalone copy of the raw image bytes stored under `key`, or `undefined` if absent.
    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.inner.get(key).map(<[u8]>::to_vec)
    }

    pub fn keys(&self) -> Vec<String> {
        self.inner.keys().map(str::to_owned).collect()
    }
}

/// Compiles canonical `DocumentSpec` JSON against hermetic `FontSet` and `ImageAssets`.
#[wasm_bindgen]
pub fn compile(
    #[wasm_bindgen(js_name = specJson)] spec_json: &str,
    fonts: &FontSet,
    images: &ImageAssets,
) -> Result<CompiledDocument, JsValue> {
    let inner = f10_core::compile(spec_json, &fonts.inner, &images.inner)
        .map_err(|err| WasmErrorPayload::from(err).into_js_error())?;
    Ok(CompiledDocument { inner })
}

/// Opaque compiled document handle exposing the audit, target inventory, PDF, PPTX,
/// and raster facade.
#[wasm_bindgen]
pub struct CompiledDocument {
    inner: f10_core::CompiledDocument,
}

#[wasm_bindgen]
impl CompiledDocument {
    /// Returns JSON-serialized `Diagnostic[]` in canonical sorted order.
    pub fn diagnostics(&self) -> Result<String, JsValue> {
        serialize_json(self.inner.diagnostics(), "diagnostics")
            .map_err(WasmErrorPayload::into_js_error)
    }

    /// Returns JSON-serialized `DocumentSummary` with canonical `diagnosticsByCode` order.
    pub fn summary(&self) -> Result<String, JsValue> {
        let summary = self.inner.summary();
        serialize_json(&summary, "document summary").map_err(WasmErrorPayload::into_js_error)
    }

    /// Returns JSON-serialized `DocumentTargets` in deterministic AST pre-order.
    pub fn targets(&self) -> Result<String, JsValue> {
        let targets = self.inner.targets();
        serialize_json(&targets, "document targets").map_err(WasmErrorPayload::into_js_error)
    }

    /// Renders deterministic Markdown inspection output (`view`: `"layout"`).
    #[wasm_bindgen(js_name = toMarkdown)]
    pub fn to_markdown(
        &self,
        view: &str,
        #[wasm_bindgen(js_name = optionsJson)] options_json: Option<String>,
    ) -> Result<String, JsValue> {
        let parsed_view = parse_markdown_view(view).map_err(WasmErrorPayload::into_js_error)?;
        let parsed_options = parse_markdown_options(options_json.as_deref())
            .map_err(WasmErrorPayload::into_js_error)?;
        self.inner
            .to_markdown(parsed_view, &parsed_options)
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())
    }

    /// Emits deterministic PDF 1.7 bytes; throws `F10Error` (`EMIT_BLOCKED`) on hard errors.
    #[wasm_bindgen(js_name = emitPdf)]
    pub fn emit_pdf(&self) -> Result<Vec<u8>, JsValue> {
        self.inner
            .emit_pdf()
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())
    }

    /// Emits deterministic debug X-Ray PDF bytes; permits documents with Pass 3 errors.
    #[wasm_bindgen(js_name = emitDebugPdf)]
    pub fn emit_debug_pdf(
        &self,
        #[wasm_bindgen(js_name = optionsJson)] options_json: Option<String>,
    ) -> Result<Vec<u8>, JsValue> {
        let parsed_options = parse_debug_pdf_options(options_json.as_deref())
            .map_err(WasmErrorPayload::into_js_error)?;
        self.inner
            .emit_debug_pdf(&parsed_options)
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())
    }

    /// Emits deterministic OOXML `.pptx` bytes; rejects invalid options, hard Pass 3 errors,
    /// mixed page sizes, or out-of-range slide dimensions.
    #[wasm_bindgen(js_name = emitPptx)]
    pub fn emit_pptx(
        &self,
        #[wasm_bindgen(js_name = optionsJson)] options_json: Option<String>,
    ) -> Result<Vec<u8>, JsValue> {
        let parsed_options =
            parse_pptx_options(options_json.as_deref()).map_err(WasmErrorPayload::into_js_error)?;
        self.inner
            .emit_pptx(&parsed_options)
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())
    }

    /// Creates an owned stateful `RasterSession` for deterministic RGBA8 and PNG frame rendering;
    /// rejects invalid options, disabled `raster` feature, or hard Pass 3 errors (`EMIT_BLOCKED`).
    #[wasm_bindgen(js_name = rasterSession)]
    pub fn raster_session(
        &self,
        #[wasm_bindgen(js_name = optionsJson)] options_json: Option<String>,
    ) -> Result<RasterSession, JsValue> {
        let parsed_options = parse_raster_options(options_json.as_deref())
            .map_err(WasmErrorPayload::into_js_error)?;
        let inner = self
            .inner
            .raster_session(&parsed_options)
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())?;
        Ok(RasterSession {
            inner,
            last_width: 0,
            last_height: 0,
        })
    }
}

/// Owned stateful pure-Rust rasterization session independent of `CompiledDocument` lifetime.
#[wasm_bindgen]
pub struct RasterSession {
    inner: f10_core::raster::RasterSession,
    last_width: u32,
    last_height: u32,
}

#[wasm_bindgen]
impl RasterSession {
    /// Returns JSON-serialized `{"width":u32,"height":u32}` pixel dimensions for `pageJson`.
    #[wasm_bindgen(js_name = pagePixelSize)]
    pub fn page_pixel_size(
        &self,
        #[wasm_bindgen(js_name = pageJson)] page_json: &str,
    ) -> Result<String, JsValue> {
        let selector = parse_page_selector(page_json).map_err(WasmErrorPayload::into_js_error)?;
        let (width, height) = self
            .inner
            .page_pixel_size(&selector)
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())?;
        serialize_json(&PixelSizePayload { width, height }, "pixel size")
            .map_err(WasmErrorPayload::into_js_error)
    }

    /// Renders `pageJson` (with optional animated `stateJson`) to opaque straight-RGBA8 bytes
    /// (`width * height * 4`, `alpha == 255`) and updates `lastFrameWidth()` / `lastFrameHeight()` on success.
    #[wasm_bindgen(js_name = renderFrame)]
    pub fn render_frame(
        &mut self,
        #[wasm_bindgen(js_name = pageJson)] page_json: &str,
        #[wasm_bindgen(js_name = stateJson)] state_json: Option<String>,
    ) -> Result<Vec<u8>, JsValue> {
        let selector = parse_page_selector(page_json).map_err(WasmErrorPayload::into_js_error)?;
        let state =
            parse_frame_state(state_json.as_deref()).map_err(WasmErrorPayload::into_js_error)?;
        let frame = self
            .inner
            .render_frame(&selector, state.as_ref())
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())?;
        self.last_width = frame.width();
        self.last_height = frame.height();
        Ok(frame.into_pixels())
    }

    /// Pixel width of the most recent successful `renderFrame()` or `renderTransition()` call (`0` before any call).
    #[wasm_bindgen(js_name = lastFrameWidth)]
    pub fn last_frame_width(&self) -> u32 {
        self.last_width
    }

    /// Pixel height of the most recent successful `renderFrame()` or `renderTransition()` call (`0` before any call).
    #[wasm_bindgen(js_name = lastFrameHeight)]
    pub fn last_frame_height(&self) -> u32 {
        self.last_height
    }

    /// Renders `pageJson` (with optional animated `stateJson`) to a deterministic PNG byte buffer.
    #[wasm_bindgen(js_name = renderPng)]
    pub fn render_png(
        &mut self,
        #[wasm_bindgen(js_name = pageJson)] page_json: &str,
        #[wasm_bindgen(js_name = stateJson)] state_json: Option<String>,
    ) -> Result<Vec<u8>, JsValue> {
        let selector = parse_page_selector(page_json).map_err(WasmErrorPayload::into_js_error)?;
        let state =
            parse_frame_state(state_json.as_deref()).map_err(WasmErrorPayload::into_js_error)?;
        self.inner
            .render_png(&selector, state.as_ref())
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())
    }

    /// Renders a cross-page transition between `fromPageJson` and `toPageJson` using `transitionJson`
    /// to opaque straight-RGBA8 bytes and updates `lastFrameWidth()` / `lastFrameHeight()` on success.
    #[wasm_bindgen(js_name = renderTransition)]
    pub fn render_transition(
        &mut self,
        #[wasm_bindgen(js_name = fromPageJson)] from_page_json: &str,
        #[wasm_bindgen(js_name = toPageJson)] to_page_json: &str,
        #[wasm_bindgen(js_name = transitionJson)] transition_json: &str,
    ) -> Result<Vec<u8>, JsValue> {
        let from_selector =
            parse_page_selector(from_page_json).map_err(WasmErrorPayload::into_js_error)?;
        let to_selector =
            parse_page_selector(to_page_json).map_err(WasmErrorPayload::into_js_error)?;
        let transition =
            parse_transition_spec(transition_json).map_err(WasmErrorPayload::into_js_error)?;
        let frame = self
            .inner
            .render_transition(&from_selector, &to_selector, &transition)
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())?;
        self.last_width = frame.width();
        self.last_height = frame.height();
        Ok(frame.into_pixels())
    }

    /// Renders a cross-page transition between `fromPageJson` and `toPageJson` using `transitionJson`
    /// to a deterministic PNG byte buffer.
    #[wasm_bindgen(js_name = renderTransitionPng)]
    pub fn render_transition_png(
        &mut self,
        #[wasm_bindgen(js_name = fromPageJson)] from_page_json: &str,
        #[wasm_bindgen(js_name = toPageJson)] to_page_json: &str,
        #[wasm_bindgen(js_name = transitionJson)] transition_json: &str,
    ) -> Result<Vec<u8>, JsValue> {
        let from_selector =
            parse_page_selector(from_page_json).map_err(WasmErrorPayload::into_js_error)?;
        let to_selector =
            parse_page_selector(to_page_json).map_err(WasmErrorPayload::into_js_error)?;
        let transition =
            parse_transition_spec(transition_json).map_err(WasmErrorPayload::into_js_error)?;
        self.inner
            .render_transition_png(&from_selector, &to_selector, &transition)
            .map_err(|err| WasmErrorPayload::from(err).into_js_error())
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        FontSet, ImageAssets, has_bundled_fonts, has_pptx_support, has_raster_support,
        has_svg_support,
    };

    #[test]
    fn capability_probes_match_compile_time_features() {
        assert_eq!(has_bundled_fonts(), cfg!(feature = "bundled-fonts"));
        assert_eq!(has_svg_support(), cfg!(feature = "svg"));
        assert_eq!(has_pptx_support(), cfg!(feature = "pptx"));
        assert_eq!(has_raster_support(), cfg!(feature = "raster"));
    }

    #[test]
    fn empty_handles_start_empty_and_hermetic() {
        let fonts = FontSet::default();
        assert_eq!(fonts.blob_count(), 0);
        assert_eq!(fonts.blob_bytes(0.0).ok(), Some(None));
        assert_eq!(fonts.blob_bytes(-0.0).ok(), Some(None));
        assert_eq!(fonts.blob_bytes(f64::from(u32::MAX)).ok(), Some(None));
        assert_eq!(fonts.face_count(), 0);
        assert!(!fonts.has_family("Instrument Sans"));
        assert!(!fonts.has_family("Arial"));
        assert!(fonts.family_names().is_empty());
        let Ok(empty_faces) = fonts.faces() else {
            panic!("empty FontSet faces() should serialize");
        };
        assert_eq!(empty_faces, "[]");

        let images = ImageAssets::default();
        assert_eq!(images.len(), 0);
        assert!(images.is_empty());
        assert!(!images.contains_key("hero"));
        assert_eq!(images.get("hero"), None);
        assert!(images.keys().is_empty());
    }

    #[test]
    fn image_assets_get_returns_exact_bytes_including_empty_and_prototype_keys() {
        let mut images = ImageAssets::new();
        images.inner.insert("hero", vec![1_u8, 2, 3]);
        images.inner.insert("empty", Vec::<u8>::new());
        images.inner.insert("", vec![9_u8]);
        images.inner.insert("__proto__", vec![4_u8, 5]);
        images.inner.insert("toString", vec![6_u8]);
        images.inner.insert("constructor", vec![7_u8, 8]);
        images.inner.insert("hero", vec![10_u8, 20]);

        assert_eq!(
            images.keys(),
            vec![
                "hero".to_owned(),
                "empty".to_owned(),
                String::new(),
                "__proto__".to_owned(),
                "toString".to_owned(),
                "constructor".to_owned(),
            ]
        );
        assert_eq!(images.get("hero"), Some(vec![10_u8, 20]));
        assert_eq!(images.get("empty"), Some(Vec::new()));
        assert_eq!(images.get(""), Some(vec![9_u8]));
        assert_eq!(images.get("__proto__"), Some(vec![4_u8, 5]));
        assert_eq!(images.get("toString"), Some(vec![6_u8]));
        assert_eq!(images.get("constructor"), Some(vec![7_u8, 8]));
        assert_eq!(images.get("missing"), None);
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn bundled_latin_font_set_blob_bytes_returns_exact_blobs_and_none_out_of_bounds() {
        let Ok(fonts) = FontSet::with_bundled_latin() else {
            panic!("bundled Latin fonts should load");
        };
        let expected_first = f10_fonts::DEFAULT_LATIN_FONTS[0].bytes;
        assert_eq!(
            fonts.blob_bytes(-0.0).ok(),
            Some(Some(expected_first.to_vec()))
        );
        for (idx, bundled) in f10_fonts::DEFAULT_LATIN_FONTS.iter().enumerate() {
            let Ok(idx_u32) = u32::try_from(idx) else {
                panic!("bundled index fits u32");
            };
            assert_eq!(
                fonts.blob_bytes(f64::from(idx_u32)).ok(),
                Some(Some(bundled.bytes.to_vec()))
            );
        }
        let Ok(bundled_len) = u32::try_from(f10_fonts::DEFAULT_LATIN_FONTS.len()) else {
            panic!("bundled length fits u32");
        };
        assert_eq!(fonts.blob_bytes(f64::from(bundled_len)).ok(), Some(None));
        assert_eq!(fonts.blob_bytes(f64::from(u32::MAX)).ok(), Some(None));
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn bundled_latin_facade_compiles_and_matches_core_outputs() {
        use f10_core::{DebugPdfOptions, MarkdownOptions, MarkdownView};

        use crate::compile;

        let Ok(fonts) = FontSet::with_bundled_latin() else {
            panic!("bundled Latin fonts should load");
        };
        assert_eq!(fonts.blob_count(), 6);
        assert_eq!(fonts.face_count(), 6);
        assert!(fonts.has_family("Instrument Sans"));
        assert!(fonts.has_family("instrument sans"));
        assert!(fonts.has_family("JetBrains Mono"));
        assert!(fonts.has_family("Newsreader"));
        assert!(fonts.has_family("newsreader"));
        assert_eq!(
            fonts.family_names(),
            vec![
                "Instrument Sans".to_owned(),
                "JetBrains Mono".to_owned(),
                "Newsreader".to_owned(),
            ]
        );

        let Ok(faces_json) = fonts.faces() else {
            panic!("faces() should serialize");
        };
        let Ok(faces_val) = serde_json::from_str::<serde_json::Value>(&faces_json) else {
            panic!("faces JSON should parse");
        };
        assert_eq!(faces_val.as_array().map(Vec::len), Some(6));

        let spec_json = serde_json::json!({
            "defaultPageSize": { "width": 400.0, "height": 200.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": {
                            "fontRole": "sans",
                            "size": 12.0,
                            "weight": 400,
                            "leading": 16.0,
                            "color": "ink"
                        }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "id": "hello-slot",
                    "width": 360.0,
                    "height": 40.0,
                    "child": {
                        "type": "text",
                        "id": "hello",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Hello WASM" }]
                    }
                }
            }]
        })
        .to_string();

        let images = ImageAssets::new();
        let Ok(wasm_doc) = compile(&spec_json, &fonts, &images) else {
            panic!("compile should succeed");
        };
        let Ok(core_doc) = f10_core::compile(&spec_json, &fonts.inner, &images.inner) else {
            panic!("core compile should succeed");
        };

        let Ok(wasm_diags) = wasm_doc.diagnostics() else {
            panic!("wasm diagnostics() should succeed");
        };
        let Ok(core_diags) = serde_json::to_string(core_doc.diagnostics()) else {
            panic!("core diagnostics should serialize");
        };
        assert_eq!(wasm_diags, core_diags);

        let Ok(wasm_summary) = wasm_doc.summary() else {
            panic!("wasm summary() should succeed");
        };
        let Ok(core_summary) = serde_json::to_string(&core_doc.summary()) else {
            panic!("core summary should serialize");
        };
        assert_eq!(wasm_summary, core_summary);

        let Ok(wasm_targets) = wasm_doc.targets() else {
            panic!("wasm targets() should succeed");
        };
        let Ok(core_targets) = serde_json::to_string(&core_doc.targets()) else {
            panic!("core targets should serialize");
        };
        assert_eq!(wasm_targets, core_targets);
        assert!(wasm_targets.contains(r#""id":"hello""#));

        let Ok(wasm_md) = wasm_doc.to_markdown("layout", None) else {
            panic!("wasm to_markdown() should succeed");
        };
        let Ok(core_md) = core_doc.to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        else {
            panic!("core to_markdown() should succeed");
        };
        assert_eq!(wasm_md, core_md);

        let Ok(wasm_pdf) = wasm_doc.emit_pdf() else {
            panic!("wasm emit_pdf() should succeed");
        };
        let Ok(core_pdf) = core_doc.emit_pdf() else {
            panic!("core emit_pdf() should succeed");
        };
        assert_eq!(wasm_pdf, core_pdf);

        let Ok(wasm_debug_pdf) = wasm_doc.emit_debug_pdf(None) else {
            panic!("wasm emit_debug_pdf() should succeed");
        };
        let Ok(core_debug_pdf) = core_doc.emit_debug_pdf(&DebugPdfOptions::default()) else {
            panic!("core emit_debug_pdf() should succeed");
        };
        assert_eq!(wasm_debug_pdf, core_debug_pdf);

        #[cfg(feature = "pptx")]
        {
            use f10_core::PptxOptions;
            use indexmap::IndexMap;

            let Ok(wasm_pptx) = wasm_doc.emit_pptx(None) else {
                panic!("wasm emit_pptx() should succeed");
            };
            let Ok(core_pptx) = core_doc.emit_pptx(&PptxOptions::default()) else {
                panic!("core emit_pptx() should succeed");
            };
            assert_eq!(wasm_pptx, core_pptx);

            let mut font_map = IndexMap::new();
            font_map.insert("Instrument Sans".to_owned(), "Arial".to_owned());
            let Ok(wasm_mapped_pptx) = wasm_doc.emit_pptx(Some(
                r#"{"fontMap":{"Instrument Sans":"Arial"}}"#.to_owned(),
            )) else {
                panic!("wasm emit_pptx(fontMap) should succeed");
            };
            let Ok(core_mapped_pptx) = core_doc.emit_pptx(&PptxOptions { font_map }) else {
                panic!("core emit_pptx(fontMap) should succeed");
            };
            assert_eq!(wasm_mapped_pptx, core_mapped_pptx);
            assert_ne!(wasm_pptx, wasm_mapped_pptx);
        }

        #[cfg(feature = "raster")]
        {
            use std::num::NonZeroU32;

            use f10_core::PageSelector;
            use f10_core::raster::{FrameState, RasterOptions, RasterSize, TransitionSpec};

            let Ok(mut wasm_sess) = wasm_doc.raster_session(None) else {
                panic!("wasm raster_session(None) should succeed");
            };
            let Ok(mut core_sess) = core_doc.raster_session(&RasterOptions::default()) else {
                panic!("core raster_session() should succeed");
            };
            let Some(p1) = NonZeroU32::new(1) else {
                panic!("1 is non-zero");
            };
            let sel = PageSelector::Number(p1);

            assert_eq!(wasm_sess.last_frame_width(), 0);
            assert_eq!(wasm_sess.last_frame_height(), 0);

            let Ok(size_json) = wasm_sess.page_pixel_size("1") else {
                panic!("wasm page_pixel_size should succeed");
            };
            let Ok((cw, ch)) = core_sess.page_pixel_size(&sel) else {
                panic!("core page_pixel_size should succeed");
            };
            assert_eq!(size_json, format!(r#"{{"width":{cw},"height":{ch}}}"#));

            let Ok(wasm_rgba) = wasm_sess.render_frame("1", None) else {
                panic!("wasm render_frame should succeed");
            };
            let Ok(core_frame) = core_sess.render_frame(&sel, None) else {
                panic!("core render_frame should succeed");
            };
            assert_eq!(wasm_sess.last_frame_width(), core_frame.width());
            assert_eq!(wasm_sess.last_frame_height(), core_frame.height());
            assert_eq!(wasm_rgba, core_frame.pixels());

            let anim_state_json =
                r#"{"overrides":[{"target":{"type":"node","id":"hello"},"opacity":0.5}]}"#;
            let Ok(anim_state) = serde_json::from_str::<FrameState>(anim_state_json) else {
                panic!("anim_state should parse");
            };
            let Ok(wasm_anim_rgba) = wasm_sess.render_frame("1", Some(anim_state_json.to_owned()))
            else {
                panic!("wasm animated render_frame should succeed");
            };
            let Ok(core_anim_frame) = core_sess.render_frame(&sel, Some(&anim_state)) else {
                panic!("core animated render_frame should succeed");
            };
            assert_eq!(wasm_anim_rgba, core_anim_frame.pixels());

            let cam_state_json = r#"{"spotlight":{"cutouts":[{"region":{"type":"target","target":{"type":"node","id":"hello-slot"}},"padding":4,"radius":4,"weight":1}],"dimOpacity":0.25,"opacity":1},"camera":{"rect":{"x":0,"y":0,"width":200,"height":100}}}"#;
            let Ok(cam_state) = serde_json::from_str::<FrameState>(cam_state_json) else {
                panic!("cam_state should parse");
            };
            let Ok(wasm_cam_rgba) = wasm_sess.render_frame("1", Some(cam_state_json.to_owned()))
            else {
                panic!("wasm camera render_frame should succeed");
            };
            let Ok(core_cam_frame) = core_sess.render_frame(&sel, Some(&cam_state)) else {
                panic!("core camera render_frame should succeed");
            };
            assert_eq!(wasm_cam_rgba, core_cam_frame.pixels());
            let Ok(wasm_cam_png) = wasm_sess.render_png("1", Some(cam_state_json.to_owned()))
            else {
                panic!("wasm camera render_png should succeed");
            };
            let Ok(core_cam_png) = core_sess.render_png(&sel, Some(&cam_state)) else {
                panic!("core camera render_png should succeed");
            };
            assert_eq!(wasm_cam_png, core_cam_png);

            let cam_tr_json = format!(
                r#"{{"kind":{{"type":"fade"}},"progress":0.5,"fromState":{cam_state_json}}}"#
            );
            let Ok(cam_tr_spec) = serde_json::from_str::<TransitionSpec>(&cam_tr_json) else {
                panic!("cam_tr_spec should parse");
            };
            let Ok(wasm_cam_tr_rgba) = wasm_sess.render_transition("1", "1", &cam_tr_json) else {
                panic!("wasm camera render_transition should succeed");
            };
            let Ok(core_cam_tr_frame) = core_sess.render_transition(&sel, &sel, &cam_tr_spec)
            else {
                panic!("core camera render_transition should succeed");
            };
            assert_eq!(wasm_cam_tr_rgba, core_cam_tr_frame.pixels());

            let Ok(wasm_png) = wasm_sess.render_png(r#""p1""#, None) else {
                panic!("wasm render_png should succeed");
            };
            let Ok(core_png) = core_sess.render_png(&PageSelector::Id("p1".to_owned()), None)
            else {
                panic!("core render_png should succeed");
            };
            assert_eq!(wasm_png, core_png);

            let tr_json = r#"{"kind":{"type":"fade"},"progress":0.5}"#;
            let Ok(tr_spec) = serde_json::from_str::<TransitionSpec>(tr_json) else {
                panic!("transition spec should parse");
            };
            let Ok(wasm_tr_rgba) = wasm_sess.render_transition("1", "1", tr_json) else {
                panic!("wasm render_transition should succeed");
            };
            let Ok(core_tr_frame) = core_sess.render_transition(&sel, &sel, &tr_spec) else {
                panic!("core render_transition should succeed");
            };
            assert_eq!(wasm_tr_rgba, core_tr_frame.pixels());
            let Ok(wasm_tr_png) = wasm_sess.render_transition_png("1", "1", tr_json) else {
                panic!("wasm render_transition_png should succeed");
            };
            let Ok(core_tr_png) = core_sess.render_transition_png(&sel, &sel, &tr_spec) else {
                panic!("core render_transition_png should succeed");
            };
            assert_eq!(wasm_tr_png, core_tr_png);

            let morph_json = format!(
                r#"{{"kind":{{"type":"morph"}},"progress":0.5,"fromState":{anim_state_json}}}"#
            );
            let Ok(morph_spec) = serde_json::from_str::<TransitionSpec>(&morph_json) else {
                panic!("morph transition spec should parse");
            };
            let Ok(wasm_morph_rgba) = wasm_sess.render_transition("1", "1", &morph_json) else {
                panic!("wasm morph render_transition should succeed");
            };
            let Ok(core_morph_frame) = core_sess.render_transition(&sel, &sel, &morph_spec) else {
                panic!("core morph render_transition should succeed");
            };
            assert_eq!(wasm_morph_rgba, core_morph_frame.pixels());
            let Ok(wasm_morph_png) = wasm_sess.render_transition_png("1", "1", &morph_json) else {
                panic!("wasm morph render_transition_png should succeed");
            };
            let Ok(core_morph_png) = core_sess.render_transition_png(&sel, &sel, &morph_spec)
            else {
                panic!("core morph render_transition_png should succeed");
            };
            assert_eq!(wasm_morph_png, core_morph_png);

            let canvas_opts_json = r#"{"size":{"type":"canvas","width":640,"height":360}}"#;
            let Ok(mut wasm_canvas) = wasm_doc.raster_session(Some(canvas_opts_json.to_owned()))
            else {
                panic!("wasm canvas raster_session should succeed");
            };
            let Ok(mut core_canvas) = core_doc.raster_session(&RasterOptions {
                size: RasterSize::Canvas {
                    width: 640,
                    height: 360,
                },
            }) else {
                panic!("core canvas raster_session should succeed");
            };
            let Ok(wasm_canvas_png) = wasm_canvas.render_png("1", None) else {
                panic!("wasm canvas render_png should succeed");
            };
            let Ok(core_canvas_png) = core_canvas.render_png(&sel, None) else {
                panic!("core canvas render_png should succeed");
            };
            assert_eq!(wasm_canvas_png, core_canvas_png);
        }
    }
}
