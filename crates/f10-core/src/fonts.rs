//! Reusable, hermetic in-memory font registry shared zero-copy across shaping and PDF emission.

use std::fmt;
use std::sync::Arc;
#[cfg(feature = "svg")]
use std::sync::OnceLock;

use indexmap::IndexMap;
use parley::fontique;
use serde::{Deserialize, Serialize};

use crate::error::{F10Error, FontRegistryResource};
use crate::id::{FontBlobId, FontFaceId};

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<FontSet>();
    assert_send_sync::<FontBytes>();
};

/// Font slant classification extracted from OpenType style metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontSlant {
    Normal,
    Italic,
    Oblique,
}

/// Shared, zero-copy font byte buffer accepted by `FontSet::register`.
#[derive(Clone)]
pub struct FontBytes(Arc<dyn AsRef<[u8]> + Send + Sync>);

impl fmt::Debug for FontBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontBytes")
            .field("len", &self.as_ref().len())
            .finish()
    }
}

impl AsRef<[u8]> for FontBytes {
    fn as_ref(&self) -> &[u8] {
        (*self.0).as_ref()
    }
}

impl From<&'static [u8]> for FontBytes {
    fn from(bytes: &'static [u8]) -> Self {
        Self(Arc::new(bytes))
    }
}

impl From<Vec<u8>> for FontBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self(Arc::new(bytes))
    }
}

impl From<Arc<[u8]>> for FontBytes {
    fn from(bytes: Arc<[u8]>) -> Self {
        // `[u8]` is `!Sized` and cannot unsize directly to `dyn AsRef<[u8]> + Send + Sync`;
        // wrapping the `Arc<[u8]>` shares the backing allocation with zero byte copies.
        Self(Arc::new(bytes))
    }
}

/// Deterministic metadata for a single registered font face.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontFaceInfo {
    pub id: FontFaceId,
    pub blob_id: FontBlobId,
    pub face_index: u32,
    pub family: String,
    pub weight: u16,
    pub slant: FontSlant,
}

#[derive(Debug, Clone)]
struct FamilyEntry {
    canonical_name: String,
    face_ids: Vec<FontFaceId>,
}

struct ProbedFace {
    face_index: u32,
    raw_family: String,
    weight: u16,
    slant: FontSlant,
    axes: Vec<String>,
}

/// Reusable, hermetic font registry with zero host OS font discovery.
#[derive(Clone)]
pub struct FontSet {
    collection: fontique::Collection,
    blobs: Vec<Arc<dyn AsRef<[u8]> + Send + Sync>>,
    faces: Vec<FontFaceInfo>,
    parley_blob_ids: IndexMap<u64, FontBlobId>,
    families: IndexMap<String, FamilyEntry>,
    krilla_fonts: IndexMap<(FontBlobId, u32), krilla::text::Font>,
    #[cfg(feature = "svg")]
    svg_fontdb: Arc<OnceLock<Arc<usvg::fontdb::Database>>>,
}

impl Default for FontSet {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for FontSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let families: Vec<&str> = self.family_names().collect();
        f.debug_struct("FontSet")
            .field("blob_count", &self.blobs.len())
            .field("face_count", &self.faces.len())
            .field("families", &families)
            .finish()
    }
}

impl FontSet {
    /// Creates an empty hermetic `FontSet` with system font discovery disabled.
    pub fn new() -> Self {
        Self {
            collection: new_hermetic_collection(),
            blobs: Vec::new(),
            faces: Vec::new(),
            parley_blob_ids: IndexMap::new(),
            families: IndexMap::new(),
            krilla_fonts: IndexMap::new(),
            #[cfg(feature = "svg")]
            svg_fontdb: Arc::new(OnceLock::new()),
        }
    }

    /// Validates and atomically registers all static faces contained in `data`.
    pub fn register(&mut self, data: impl Into<FontBytes>) -> Result<&[FontFaceInfo], F10Error> {
        let shared = data.into().0;
        let bytes = (*shared).as_ref();

        if bytes.is_empty() {
            return Err(F10Error::EmptyFontData);
        }

        let blob_id = next_blob_id(self.blobs.len())?;
        let expected_ttc_faces = parse_expected_ttc_face_count(bytes)?;

        // Probe in an isolated local collection so failed registrations never mutate `self`.
        let mut probe = new_hermetic_collection();
        let blob = fontique::Blob::new(Arc::clone(&shared));
        let registered = probe.register_fonts(blob.clone(), None);

        let mut probed_faces = Vec::new();
        for (family_id, font_infos) in registered {
            let Some(family_name) = probe.family_name(family_id) else {
                return Err(F10Error::InvalidFont {
                    reason: "font face missing family name".to_owned(),
                });
            };
            let raw_family = family_name.to_owned();
            for info in font_infos {
                let axes = info
                    .axes()
                    .iter()
                    .map(|axis| axis.tag.to_string())
                    .collect();
                probed_faces.push(ProbedFace {
                    face_index: info.index(),
                    raw_family: raw_family.clone(),
                    weight: convert_weight(info.weight()),
                    slant: convert_slant(info.style()),
                    axes,
                });
            }
        }

        // `fontique::Collection::register_fonts` iterates a `HashMap`; sort by `face_index`
        // so face IDs, family registration order, and error selection are 100% deterministic.
        probed_faces.sort_by_key(|face| face.face_index);

        if probed_faces.is_empty() {
            return Err(F10Error::InvalidFont {
                reason: "no valid font faces found".to_owned(),
            });
        }

        if let Some(expected) = expected_ttc_faces
            && u32::try_from(probed_faces.len()).ok() != Some(expected)
        {
            return Err(F10Error::InvalidFont {
                reason: format!(
                    "TrueType collection declares {expected} faces, but only {} valid faces were parsed",
                    probed_faces.len()
                ),
            });
        }

        let first_face_raw = check_face_capacity(self.faces.len(), probed_faces.len())?;

        let mut validated_krilla_fonts = Vec::with_capacity(probed_faces.len());
        for face in &probed_faces {
            if !face.axes.is_empty() {
                let display_family = self
                    .families
                    .get(&normalize_family_key(&face.raw_family))
                    .map_or_else(
                        || face.raw_family.clone(),
                        |entry| entry.canonical_name.clone(),
                    );
                return Err(F10Error::UnsupportedVariableFont {
                    family: display_family,
                    face_index: face.face_index,
                    axes: face.axes.clone(),
                });
            }

            let krilla_data = krilla::Data::from(Arc::clone(&shared));
            let Some(krilla_font) = krilla::text::Font::new(krilla_data, face.face_index) else {
                return Err(F10Error::InvalidFont {
                    reason: format!(
                        "font face {} (`{}`) could not be loaded by PDF backend",
                        face.face_index, face.raw_family
                    ),
                });
            };
            validated_krilla_fonts.push((face.face_index, krilla_font));
        }

        // Commit phase: infallible.
        let parley_blob_id = blob.id();
        self.collection.register_fonts(blob, None);
        self.blobs.push(shared);
        self.parley_blob_ids.insert(parley_blob_id, blob_id);
        #[cfg(feature = "svg")]
        {
            self.svg_fontdb = Arc::new(OnceLock::new());
        }

        for (face_index, krilla_font) in validated_krilla_fonts {
            self.krilla_fonts.insert((blob_id, face_index), krilla_font);
        }

        let start_idx = self.faces.len();
        let mut next_face_raw = first_face_raw;
        for face in probed_faces {
            let face_id = FontFaceId::new(next_face_raw);
            next_face_raw = next_face_raw.saturating_add(1);

            let family_key = normalize_family_key(&face.raw_family);
            let entry = self
                .families
                .entry(family_key)
                .or_insert_with(|| FamilyEntry {
                    canonical_name: face.raw_family,
                    face_ids: Vec::new(),
                });
            let canonical_family = entry.canonical_name.clone();
            entry.face_ids.push(face_id);

            self.faces.push(FontFaceInfo {
                id: face_id,
                blob_id,
                face_index: face.face_index,
                family: canonical_family,
                weight: face.weight,
                slant: face.slant,
            });
        }

        Ok(self.faces.split_at(start_idx).1)
    }

    pub fn blob_count(&self) -> usize {
        self.blobs.len()
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn faces(&self) -> &[FontFaceInfo] {
        &self.faces
    }

    pub fn face(&self, id: FontFaceId) -> Option<&FontFaceInfo> {
        self.faces.get(id.as_usize())
    }

    pub fn blob_bytes(&self, id: FontBlobId) -> Option<&[u8]> {
        self.blobs.get(id.as_usize()).map(|blob| (**blob).as_ref())
    }

    pub fn has_family(&self, name: &str) -> bool {
        self.families.contains_key(&normalize_family_key(name))
    }

    pub fn family_names(&self) -> impl Iterator<Item = &str> {
        self.families
            .values()
            .map(|entry| entry.canonical_name.as_str())
    }

    pub fn family_faces(&self, name: &str) -> Option<&[FontFaceId]> {
        self.families
            .get(&normalize_family_key(name))
            .map(|entry| entry.face_ids.as_slice())
    }

    /// Resolves `name` case-insensitively to its canonical family name and registered face IDs.
    pub(crate) fn resolve_family(&self, name: &str) -> Option<(&str, &[FontFaceId])> {
        self.families
            .get(&normalize_family_key(name))
            .map(|entry| (entry.canonical_name.as_str(), entry.face_ids.as_slice()))
    }

    #[cfg(test)]
    pub(crate) fn shared_blob(&self, id: FontBlobId) -> Option<Arc<dyn AsRef<[u8]> + Send + Sync>> {
        self.blobs.get(id.as_usize()).map(Arc::clone)
    }

    /// Lazily constructs a hermetic `usvg::fontdb::Database` backed strictly by registered `FontSet` blobs.
    #[cfg(feature = "svg")]
    pub(crate) fn svg_fontdb(&self) -> Arc<usvg::fontdb::Database> {
        Arc::clone(self.svg_fontdb.get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            for shared in &self.blobs {
                db.load_font_source(usvg::fontdb::Source::Binary(Arc::clone(shared)));
            }
            Arc::new(db)
        }))
    }

    pub(crate) fn blob_id_for_parley_blob(&self, parley_blob_id: u64) -> Option<FontBlobId> {
        self.parley_blob_ids.get(&parley_blob_id).copied()
    }

    pub(crate) fn krilla_font(
        &self,
        blob_id: FontBlobId,
        face_index: u32,
    ) -> Option<&krilla::text::Font> {
        self.krilla_fonts.get(&(blob_id, face_index))
    }

    pub(crate) fn to_parley_font_context(&self) -> parley::FontContext {
        parley::FontContext {
            collection: self.collection.clone(),
            source_cache: fontique::SourceCache::new(fontique::SourceCacheOptions {
                shared: false,
            }),
        }
    }
}

fn new_hermetic_collection() -> fontique::Collection {
    fontique::Collection::new(fontique::CollectionOptions {
        shared: false,
        system_fonts: false,
    })
}

/// Normalizes a family name using per-char Unicode lowering to match `fontique::FamilyNameMap`.
fn normalize_family_key(name: &str) -> String {
    name.chars().flat_map(char::to_lowercase).collect()
}

fn parse_expected_ttc_face_count(bytes: &[u8]) -> Result<Option<u32>, F10Error> {
    if bytes.get(0..4) != Some(b"ttcf".as_slice()) {
        return Ok(None);
    }
    let Some(count_slice) = bytes.get(8..12) else {
        return Err(F10Error::InvalidFont {
            reason: "truncated TrueType collection header".to_owned(),
        });
    };
    let Ok(count_bytes) = <[u8; 4]>::try_from(count_slice) else {
        return Err(F10Error::InvalidFont {
            reason: "truncated TrueType collection header".to_owned(),
        });
    };
    let face_count = u32::from_be_bytes(count_bytes);
    if face_count == 0 {
        return Err(F10Error::InvalidFont {
            reason: "TrueType collection declares zero faces".to_owned(),
        });
    }
    Ok(Some(face_count))
}

fn next_blob_id(current_blob_count: usize) -> Result<FontBlobId, F10Error> {
    let raw =
        u32::try_from(current_blob_count).map_err(|_| F10Error::FontRegistryCapacityExceeded {
            resource: FontRegistryResource::Blobs,
        })?;
    Ok(FontBlobId::new(raw))
}

fn check_face_capacity(
    current_face_count: usize,
    additional_faces: usize,
) -> Result<u32, F10Error> {
    let start =
        u32::try_from(current_face_count).map_err(|_| F10Error::FontRegistryCapacityExceeded {
            resource: FontRegistryResource::Faces,
        })?;
    let additional =
        u32::try_from(additional_faces).map_err(|_| F10Error::FontRegistryCapacityExceeded {
            resource: FontRegistryResource::Faces,
        })?;
    if additional > 0 && start.checked_add(additional - 1).is_none() {
        return Err(F10Error::FontRegistryCapacityExceeded {
            resource: FontRegistryResource::Faces,
        });
    }
    Ok(start)
}

fn convert_weight(weight: fontique::FontWeight) -> u16 {
    let raw = weight.value();
    if raw.is_finite() {
        raw.round().clamp(1.0, 1000.0) as u16
    } else {
        400
    }
}

fn convert_slant(style: fontique::FontStyle) -> FontSlant {
    match style {
        fontique::FontStyle::Normal => FontSlant::Normal,
        fontique::FontStyle::Italic => FontSlant::Italic,
        fontique::FontStyle::Oblique(_) => FontSlant::Oblique,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use f10_fonts::DEFAULT_LATIN_FONTS;
    use parley::{
        FontFamily, FontFamilyName, FontStyle, FontWeight, Layout, LayoutContext,
        PositionedLayoutItem, StyleProperty,
    };

    use crate::error::{ErrorCode, F10Error, FontRegistryResource};
    use crate::fonts::{
        FontFaceInfo, FontSet, FontSlant, check_face_capacity, new_hermetic_collection,
        next_blob_id,
    };
    use crate::id::{FontBlobId, FontFaceId};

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
                let orig =
                    u32::from_be_bytes(out[rec_offset + 8..rec_offset + 12].try_into().unwrap());
                let patched = orig.checked_add(face_offset).unwrap();
                out[rec_offset + 8..rec_offset + 12].copy_from_slice(&patched.to_be_bytes());
            }
        }
        out
    }

    #[test]
    fn empty_font_set_parley_context_is_hermetic() {
        let font_set = FontSet::new();
        let mut font_cx = font_set.to_parley_font_context();
        let names: Vec<String> = font_cx
            .collection
            .family_names()
            .map(str::to_owned)
            .collect();
        assert!(names.is_empty(), "expected zero OS families, got {names:?}");

        for os_family in [
            "Arial",
            "DejaVu Sans",
            "Liberation Sans",
            "Noto Sans",
            "Helvetica",
        ] {
            assert_eq!(font_cx.collection.family_id(os_family), None);
        }
        assert!(font_set.shared_blob(FontBlobId::new(0)).is_none());
        assert!(font_set.krilla_font(FontBlobId::new(0), 0).is_none());
        assert_eq!(font_set.blob_id_for_parley_blob(0), None);
    }

    #[test]
    fn bundled_fonts_wire_parley_krilla_and_shared_blobs() {
        let mut font_set = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            font_set.register(bundled.bytes).unwrap();
        }

        for face in font_set.faces() {
            assert!(
                font_set
                    .krilla_font(face.blob_id, face.face_index)
                    .is_some(),
                "missing krilla font for {:?}",
                face
            );
            assert!(font_set.krilla_font(face.blob_id, 1).is_none());

            let shared = font_set.shared_blob(face.blob_id).unwrap();
            let raw = font_set.blob_bytes(face.blob_id).unwrap();
            assert_eq!((*shared).as_ref().as_ptr(), raw.as_ptr());
        }
        assert!(font_set.krilla_font(FontBlobId::new(99), 0).is_none());
        assert!(font_set.shared_blob(FontBlobId::new(99)).is_none());

        let mut font_cx = font_set.to_parley_font_context();
        let mut mapped_blobs = BTreeSet::new();

        for (family_name, expected_faces) in [
            ("Instrument Sans", 6_usize),
            ("IBM Plex Mono", 2),
            ("Newsreader 16pt", 4),
        ] {
            let family = font_cx.collection.family_by_name(family_name).unwrap();
            assert_eq!(family.fonts().len(), expected_faces);
            for font in family.fonts() {
                let blob = font.load(Some(&mut font_cx.source_cache)).unwrap();
                let blob_id = font_set.blob_id_for_parley_blob(blob.id()).unwrap();
                assert!(font_set.krilla_font(blob_id, font.index()).is_some());
                mapped_blobs.insert(blob_id);
            }
        }
        assert_eq!(mapped_blobs.len(), 12);

        // End-to-end shaping bridge: shaped glyph runs map back to exact FontBlobId and krilla_font,
        // resolving real static faces with zero faux bold/italic synthesis.
        let mut layout_cx: LayoutContext<[u8; 4]> = LayoutContext::new();
        for (family, weight, style, expected_blob_id) in [
            (
                "Instrument Sans",
                FontWeight::NORMAL,
                FontStyle::Normal,
                FontBlobId::new(0),
            ),
            (
                "Instrument Sans",
                FontWeight::NORMAL,
                FontStyle::Italic,
                FontBlobId::new(1),
            ),
            (
                "Newsreader 16pt",
                FontWeight::NORMAL,
                FontStyle::Normal,
                FontBlobId::new(8),
            ),
            (
                "Newsreader 16pt",
                FontWeight::NORMAL,
                FontStyle::Italic,
                FontBlobId::new(9),
            ),
            (
                "Newsreader 16pt",
                FontWeight::BOLD,
                FontStyle::Normal,
                FontBlobId::new(10),
            ),
            (
                "Newsreader 16pt",
                FontWeight::BOLD,
                FontStyle::Italic,
                FontBlobId::new(11),
            ),
        ] {
            let mut builder = layout_cx.ranged_builder(&mut font_cx, "Hello 123", 1.0, false);
            builder.push_default(StyleProperty::FontFamily(FontFamily::Single(
                FontFamilyName::named(family),
            )));
            builder.push_default(StyleProperty::FontSize(12.0));
            builder.push_default(StyleProperty::FontWeight(weight));
            builder.push_default(StyleProperty::FontStyle(style));
            let mut layout: Layout<[u8; 4]> = builder.build("Hello 123");
            layout.break_all_lines(None);

            let mut shaped_runs = 0_usize;
            for line in layout.lines() {
                for item in line.items() {
                    if let PositionedLayoutItem::GlyphRun(glyph_run) = item {
                        let run = glyph_run.run();
                        let font = run.font();
                        let blob_id = font_set.blob_id_for_parley_blob(font.data.id()).unwrap();
                        assert_eq!(blob_id, expected_blob_id);
                        assert!(!run.synthesis().any());
                        assert!(font_set.krilla_font(blob_id, font.index).is_some());
                        shaped_runs += 1;
                    }
                }
            }
            assert!(shaped_runs > 0);
        }
    }

    #[test]
    fn independent_font_sets_have_distinct_parley_blob_ids_and_ttc_bridges() {
        let ttc = Arc::<[u8]>::from(pack_ttc(&[
            DEFAULT_LATIN_FONTS[0].bytes,
            DEFAULT_LATIN_FONTS[6].bytes,
        ]));

        let mut set_a = FontSet::new();
        let mut set_b = FontSet::new();
        set_a.register(Arc::clone(&ttc)).unwrap();
        set_b.register(Arc::clone(&ttc)).unwrap();

        assert_eq!(set_a.faces(), set_b.faces());
        assert!(set_a.krilla_font(FontBlobId::new(0), 0).is_some());
        assert!(set_a.krilla_font(FontBlobId::new(0), 1).is_some());
        assert!(set_a.krilla_font(FontBlobId::new(0), 2).is_none());
        assert!(set_b.krilla_font(FontBlobId::new(0), 0).is_some());
        assert!(set_b.krilla_font(FontBlobId::new(0), 1).is_some());

        let mut cx_a = set_a.to_parley_font_context();
        let mut cx_b = set_b.to_parley_font_context();

        let blob_a = cx_a
            .collection
            .family_by_name("Instrument Sans")
            .unwrap()
            .fonts()[0]
            .load(Some(&mut cx_a.source_cache))
            .unwrap();
        let blob_b = cx_b
            .collection
            .family_by_name("Instrument Sans")
            .unwrap()
            .fonts()[0]
            .load(Some(&mut cx_b.source_cache))
            .unwrap();

        assert_ne!(
            blob_a.id(),
            blob_b.id(),
            "independent FontSet instances must use process-unique parley Blob IDs"
        );
        assert_eq!(
            set_a.blob_id_for_parley_blob(blob_a.id()),
            Some(FontBlobId::new(0))
        );
        assert_eq!(set_a.blob_id_for_parley_blob(blob_b.id()), None);
        assert_eq!(
            set_b.blob_id_for_parley_blob(blob_b.id()),
            Some(FontBlobId::new(0))
        );
        assert_eq!(set_b.blob_id_for_parley_blob(blob_a.id()), None);
    }

    #[test]
    fn failed_registration_leaves_internal_bridges_unchanged() {
        let mut font_set = FontSet::new();
        font_set.register(DEFAULT_LATIN_FONTS[0].bytes).unwrap();

        assert!(font_set.register(&b"not-a-font"[..]).is_err());

        let mut font_cx = font_set.to_parley_font_context();
        let names: Vec<String> = font_cx
            .collection
            .family_names()
            .map(str::to_owned)
            .collect();
        assert_eq!(names, vec!["Instrument Sans"]);
        assert!(font_set.krilla_font(FontBlobId::new(0), 0).is_some());
        assert!(font_set.krilla_font(FontBlobId::new(1), 0).is_none());
    }

    fn patch_utf16_name_table(font_bytes: &[u8], needle: &str, replacement: &str) -> Vec<u8> {
        let needle_utf16: Vec<u8> = needle.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let repl_utf16: Vec<u8> = replacement
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert_eq!(needle_utf16.len(), repl_utf16.len());

        let mut out = font_bytes.to_vec();
        let num_tables = usize::from(u16::from_be_bytes([out[4], out[5]]));
        for idx in 0..num_tables {
            let rec = 12 + idx * 16;
            if &out[rec..rec + 4] == b"name" {
                let offset = usize::try_from(u32::from_be_bytes(
                    out[rec + 8..rec + 12].try_into().unwrap(),
                ))
                .unwrap();
                let length = usize::try_from(u32::from_be_bytes(
                    out[rec + 12..rec + 16].try_into().unwrap(),
                ))
                .unwrap();
                let table = &mut out[offset..offset + length];
                let mut pos = 0;
                while pos + needle_utf16.len() <= table.len() {
                    if &table[pos..pos + needle_utf16.len()] == needle_utf16.as_slice() {
                        table[pos..pos + repl_utf16.len()].copy_from_slice(&repl_utf16);
                        pos += repl_utf16.len();
                    } else {
                        pos += 1;
                    }
                }
                break;
            }
        }
        out
    }

    fn strip_sfnt_table(font_bytes: &[u8], tag_to_remove: &[u8; 4]) -> Vec<u8> {
        let num_tables = usize::from(u16::from_be_bytes([font_bytes[4], font_bytes[5]]));
        let mut records = Vec::with_capacity(num_tables);
        for idx in 0..num_tables {
            let rec = 12 + idx * 16;
            if &font_bytes[rec..rec + 4] != tag_to_remove {
                records.push(&font_bytes[rec..rec + 16]);
            }
        }
        assert_eq!(
            records.len(),
            num_tables - 1,
            "expected table {:?} to be present",
            core::str::from_utf8(tag_to_remove)
        );

        let new_num = u16::try_from(records.len()).unwrap();
        let entry_selector = u16::try_from(new_num.ilog2()).unwrap();
        let search_range = (1_u16 << entry_selector) * 16;
        let range_shift = new_num * 16 - search_range;

        let mut out = font_bytes.to_vec();
        out[4..6].copy_from_slice(&new_num.to_be_bytes());
        out[6..8].copy_from_slice(&search_range.to_be_bytes());
        out[8..10].copy_from_slice(&entry_selector.to_be_bytes());
        out[10..12].copy_from_slice(&range_shift.to_be_bytes());
        for (idx, record) in records.iter().enumerate() {
            let dst = 12 + idx * 16;
            out[dst..dst + 16].copy_from_slice(record);
        }
        out
    }

    #[test]
    fn family_lookup_matches_fontique_case_folding() {
        let greek_upper = "IBM Plex Mon\u{03A3}";
        let greek_medial = "ibm plex mon\u{03C3}";
        let greek_final = "ibm plex mon\u{03C2}";
        assert_eq!(greek_upper.to_lowercase(), greek_final);

        let font_upper =
            patch_utf16_name_table(DEFAULT_LATIN_FONTS[6].bytes, "IBM Plex Mono", greek_upper);
        let font_final =
            patch_utf16_name_table(DEFAULT_LATIN_FONTS[7].bytes, "IBM Plex Mono", greek_final);

        let mut font_set = FontSet::new();
        let added = font_set.register(font_upper).unwrap();
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].family, greek_upper);

        let mut font_cx = font_set.to_parley_font_context();
        for query in [greek_upper, greek_medial, greek_final] {
            let fontique_found = font_cx.collection.family_id(query).is_some();
            assert_eq!(
                font_set.has_family(query),
                fontique_found,
                "FontSet::has_family diverged from fontique for query {query:?}"
            );
            assert_eq!(
                font_set.family_faces(query).is_some(),
                fontique_found,
                "FontSet::family_faces diverged from fontique for query {query:?}"
            );
        }
        assert!(font_set.has_family(greek_medial));
        assert!(!font_set.has_family(greek_final));

        // Registering the final-sigma variant stays distinct in both `FontSet` and `fontique`.
        font_set.register(font_final).unwrap();
        let mut font_cx = font_set.to_parley_font_context();
        let families: Vec<&str> = font_set.family_names().collect();
        assert_eq!(families, vec![greek_upper, greek_final]);
        assert_eq!(font_cx.collection.family_names().count(), 2);
    }

    #[test]
    fn resolve_family_returns_canonical_name_and_faces_or_none() {
        let empty = FontSet::new();
        assert_eq!(empty.resolve_family("Instrument Sans"), None);
        assert_eq!(empty.resolve_family("Arial"), None);

        let mut font_set = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            font_set.register(bundled.bytes).unwrap();
        }

        let expected_sans = font_set.family_faces("Instrument Sans").unwrap();
        assert_eq!(expected_sans.len(), 6);
        for query in ["Instrument Sans", "instrument sans", "INSTRUMENT SANS"] {
            assert_eq!(
                font_set.resolve_family(query),
                Some(("Instrument Sans", expected_sans)),
                "expected canonical casing for {query:?}"
            );
        }

        let expected_mono = font_set.family_faces("IBM Plex Mono").unwrap();
        assert_eq!(expected_mono.len(), 2);
        assert_eq!(
            font_set.resolve_family("ibm plex mono"),
            Some(("IBM Plex Mono", expected_mono))
        );

        let expected_serif = font_set.family_faces("Newsreader 16pt").unwrap();
        assert_eq!(expected_serif.len(), 4);
        assert_eq!(
            font_set.resolve_family("newsreader 16pt"),
            Some(("Newsreader 16pt", expected_serif))
        );

        assert_eq!(font_set.resolve_family("Missing Family"), None);
        assert_eq!(font_set.resolve_family("Arial"), None);
    }

    #[test]
    fn krilla_rejected_font_rolls_back_atomically() {
        let no_head_font = strip_sfnt_table(DEFAULT_LATIN_FONTS[6].bytes, b"head");

        // Confirm `fontique` accepts the stripped face so `FontSet::register` genuinely exercises
        // the `krilla::text::Font::new == None` rejection path.
        let mut probe = new_hermetic_collection();
        let probed = probe.register_fonts(
            parley::fontique::Blob::new(Arc::new(no_head_font.clone())),
            None,
        );
        assert!(
            !probed.is_empty(),
            "test fixture must pass fontique probing to exercise krilla rejection"
        );

        let mut font_set = FontSet::new();
        font_set.register(DEFAULT_LATIN_FONTS[0].bytes).unwrap();
        let before_faces = font_set.faces().to_vec();

        let err = font_set.register(no_head_font).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidFont);
        let F10Error::InvalidFont { reason } = err else {
            panic!("expected InvalidFont, got {err:?}");
        };
        assert!(
            reason.contains("PDF backend"),
            "unexpected reason: {reason}"
        );

        assert_eq!(font_set.blob_count(), 1);
        assert_eq!(font_set.face_count(), 1);
        assert_eq!(font_set.faces(), before_faces.as_slice());
        let families: Vec<&str> = font_set.family_names().collect();
        assert_eq!(families, vec!["Instrument Sans"]);
        assert!(font_set.krilla_font(FontBlobId::new(0), 0).is_some());
        assert!(font_set.krilla_font(FontBlobId::new(1), 0).is_none());
        let mut font_cx = font_set.to_parley_font_context();
        let parley_families: Vec<String> = font_cx
            .collection
            .family_names()
            .map(str::to_owned)
            .collect();
        assert_eq!(parley_families, vec!["Instrument Sans"]);
    }

    #[test]
    fn capacity_checks_enforce_u32_limits() {
        assert_eq!(
            next_blob_id(u32::MAX as usize).unwrap(),
            FontBlobId::new(u32::MAX)
        );
        assert_eq!(check_face_capacity(u32::MAX as usize, 1).unwrap(), u32::MAX);

        let err_faces = check_face_capacity(u32::MAX as usize, 2).unwrap_err();
        assert_eq!(err_faces.code(), ErrorCode::FontRegistryCapacityExceeded);
        assert!(matches!(
            err_faces,
            F10Error::FontRegistryCapacityExceeded {
                resource: FontRegistryResource::Faces
            }
        ));

        #[cfg(target_pointer_width = "64")]
        {
            let over = (u32::MAX as usize) + 1;
            let err_blobs = next_blob_id(over).unwrap_err();
            assert_eq!(err_blobs.code(), ErrorCode::FontRegistryCapacityExceeded);
            assert!(matches!(
                err_blobs,
                F10Error::FontRegistryCapacityExceeded {
                    resource: FontRegistryResource::Blobs
                }
            ));

            let err_faces_over = check_face_capacity(over, 1).unwrap_err();
            assert!(matches!(
                err_faces_over,
                F10Error::FontRegistryCapacityExceeded {
                    resource: FontRegistryResource::Faces
                }
            ));
        }
    }

    #[cfg(feature = "svg")]
    #[test]
    fn svg_fontdb_is_hermetic_cached_and_invalidated_on_register() {
        let mut font_set = FontSet::new();
        let empty_db = font_set.svg_fontdb();
        assert_eq!(empty_db.len(), 0);
        for os_family in [
            "Arial",
            "DejaVu Sans",
            "Liberation Sans",
            "Noto Sans",
            "Helvetica",
            "Times New Roman",
        ] {
            let query = usvg::fontdb::Query {
                families: &[usvg::fontdb::Family::Name(os_family)],
                ..usvg::fontdb::Query::default()
            };
            assert_eq!(
                empty_db.query(&query),
                None,
                "unexpected host OS font resolved in svg_fontdb: {os_family}"
            );
        }

        // Repeated calls reuse the cached Arc<Database>.
        assert!(Arc::ptr_eq(&empty_db, &font_set.svg_fontdb()));

        // Registering a font invalidates the cache and populates exclusively registered blobs.
        font_set.register(DEFAULT_LATIN_FONTS[0].bytes).unwrap();
        let after_first = font_set.svg_fontdb();
        assert!(!Arc::ptr_eq(&empty_db, &after_first));
        assert_eq!(after_first.len(), 1);
        assert!(
            after_first
                .query(&usvg::fontdb::Query {
                    families: &[usvg::fontdb::Family::Name("Instrument Sans")],
                    ..usvg::fontdb::Query::default()
                })
                .is_some()
        );
        assert!(
            after_first
                .query(&usvg::fontdb::Query {
                    families: &[usvg::fontdb::Family::Name("IBM Plex Mono")],
                    ..usvg::fontdb::Query::default()
                })
                .is_none()
        );

        // Failed registration preserves the cached Arc<Database> atomically.
        assert!(font_set.register(&b"not-a-font"[..]).is_err());
        assert!(Arc::ptr_eq(&after_first, &font_set.svg_fontdb()));

        // Cloned snapshots stay isolated from later mutations to the original FontSet.
        let snapshot = font_set.clone();
        assert!(Arc::ptr_eq(&after_first, &snapshot.svg_fontdb()));

        font_set.register(DEFAULT_LATIN_FONTS[6].bytes).unwrap();
        let after_second = font_set.svg_fontdb();
        assert!(!Arc::ptr_eq(&after_first, &after_second));
        assert_eq!(after_second.len(), 2);
        assert!(
            after_second
                .query(&usvg::fontdb::Query {
                    families: &[usvg::fontdb::Family::Name("IBM Plex Mono")],
                    ..usvg::fontdb::Query::default()
                })
                .is_some()
        );
        assert_eq!(snapshot.svg_fontdb().len(), 1);
    }

    #[test]
    fn font_face_info_serializes_with_camel_case_fields() {
        let faces = vec![
            FontFaceInfo {
                id: FontFaceId::new(0),
                blob_id: FontBlobId::new(0),
                face_index: 0,
                family: "Instrument Sans".to_owned(),
                weight: 400,
                slant: FontSlant::Normal,
            },
            FontFaceInfo {
                id: FontFaceId::new(1),
                blob_id: FontBlobId::new(1),
                face_index: 0,
                family: "Instrument Sans".to_owned(),
                weight: 400,
                slant: FontSlant::Italic,
            },
            FontFaceInfo {
                id: FontFaceId::new(2),
                blob_id: FontBlobId::new(2),
                face_index: 1,
                family: "IBM Plex Mono".to_owned(),
                weight: 700,
                slant: FontSlant::Oblique,
            },
        ];

        assert_eq!(
            serde_json::to_value(&faces).unwrap(),
            serde_json::json!([
                {
                    "id": 0,
                    "blobId": 0,
                    "faceIndex": 0,
                    "family": "Instrument Sans",
                    "weight": 400,
                    "slant": "normal"
                },
                {
                    "id": 1,
                    "blobId": 1,
                    "faceIndex": 0,
                    "family": "Instrument Sans",
                    "weight": 400,
                    "slant": "italic"
                },
                {
                    "id": 2,
                    "blobId": 2,
                    "faceIndex": 1,
                    "family": "IBM Plex Mono",
                    "weight": 700,
                    "slant": "oblique"
                }
            ])
        );
    }
}
