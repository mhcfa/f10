//! Layer 1 PPTX context: validated `fontMap` wrapper and per-slide ID / relationship registry.

use indexmap::IndexMap;

use crate::compiler::bind::BoundDocument;
use crate::compiler::emit::PptxOptions;
use crate::compiler::emit::common::validate_internal_link_target;
use crate::compiler::emit::pptx::xml::{XmlWriter, is_xml_1_0_char};
use crate::compiler::ingest::ValidatedLinkTarget;
use crate::error::{EmitTarget, F10Error};
use crate::fonts::normalize_family_key;

pub(super) const XMLNS_RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
pub(super) const XMLNS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub(super) const XMLNS_R: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(super) const XMLNS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
pub(super) const REL_TYPE_SLIDE_LAYOUT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout";
const REL_TYPE_HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
const REL_TYPE_IMAGE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
pub(super) const REL_TYPE_SLIDE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide";

/// Validated, Unicode-lowercased `fontMap` parsed once at the `emit_pptx` boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedFontMap(IndexMap<String, String>);

impl ValidatedFontMap {
    /// Validates `options.font_map` and normalizes keys with `fonts::normalize_family_key`.
    pub(crate) fn parse(options: &PptxOptions) -> Result<Self, F10Error> {
        let mut normalized = IndexMap::with_capacity(options.font_map.len());
        for (raw_key, raw_target) in &options.font_map {
            validate_font_name("fontMap key", raw_key)?;
            validate_font_name(&format!("fontMap target for `{raw_key}`"), raw_target)?;
            let key = normalize_family_key(raw_key);
            if normalized.contains_key(&key) {
                return Err(F10Error::InvalidPptxOptions {
                    reason: format!(
                        "duplicate fontMap key `{raw_key}` after case-insensitive normalization"
                    ),
                });
            }
            normalized.insert(key, raw_target.clone());
        }
        Ok(Self(normalized))
    }

    /// Maps `family` case-insensitively through this validated font map, returning `family` if unmapped.
    pub(super) fn resolve<'a>(&'a self, family: &'a str) -> &'a str {
        if self.0.is_empty() {
            return family;
        }
        let key = normalize_family_key(family);
        self.0.get(&key).map_or(family, String::as_str)
    }
}

fn validate_font_name(label: &str, value: &str) -> Result<(), F10Error> {
    if value.trim().is_empty() {
        return Err(F10Error::InvalidPptxOptions {
            reason: format!("{label} must not be empty or whitespace-only"),
        });
    }
    if let Some(bad) = value
        .chars()
        .find(|&ch| ch.is_control() || !is_xml_1_0_char(ch))
    {
        return Err(F10Error::InvalidPptxOptions {
            reason: format!(
                "{label} `{value}` contains forbidden character U+{:04X}",
                u32::from(bad)
            ),
        });
    }
    Ok(())
}

/// Registered per-slide link reference returned by `SlideContext::register_link`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RegisteredLink {
    pub rel_id: String,
    pub is_internal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum SlideLinkKey {
    External(String),
    InternalSlide(usize),
}

struct SlideRelEntry {
    id: String,
    rel_type: &'static str,
    target: String,
    external: bool,
}

/// Per-slide state owning monotonic `cNvPr` IDs (`>= 2`) and deduplicated slide relationships
/// (`rId1` reserved for `../slideLayouts/slideLayout1.xml`, links/media allocated from `rId2..`).
pub(super) struct SlideContext {
    next_shape_id: u32,
    next_rel_num: u32,
    rels: Vec<SlideRelEntry>,
    link_ids: IndexMap<SlideLinkKey, String>,
    media_ids: IndexMap<String, String>,
}

impl SlideContext {
    pub(super) fn new() -> Self {
        Self {
            next_shape_id: 2,
            next_rel_num: 2,
            rels: vec![SlideRelEntry {
                id: "rId1".to_owned(),
                rel_type: REL_TYPE_SLIDE_LAYOUT,
                target: "../slideLayouts/slideLayout1.xml".to_owned(),
                external: false,
            }],
            link_ids: IndexMap::new(),
            media_ids: IndexMap::new(),
        }
    }

    /// Allocates the next monotonic `cNvPr` shape ID starting at `2` (`1` is reserved for root `<p:spTree>`).
    pub(super) fn next_shape_id(&mut self) -> Result<u32, F10Error> {
        let id = self.next_shape_id;
        self.next_shape_id = id.checked_add(1).ok_or_else(|| F10Error::PptxEmitFailed {
            reason: "slide shape ID capacity exceeded".to_owned(),
        })?;
        Ok(id)
    }

    /// Registers (or reuses) a deduplicated per-slide hyperlink relationship.
    pub(super) fn register_link(
        &mut self,
        doc: &BoundDocument,
        target: &ValidatedLinkTarget,
    ) -> Result<RegisteredLink, F10Error> {
        match target {
            ValidatedLinkTarget::External(url) => {
                let key = SlideLinkKey::External(url.clone());
                if let Some(existing) = self.link_ids.get(&key) {
                    return Ok(RegisteredLink {
                        rel_id: existing.clone(),
                        is_internal: false,
                    });
                }
                let rel_id = self.alloc_rel_id()?;
                self.rels.push(SlideRelEntry {
                    id: rel_id.clone(),
                    rel_type: REL_TYPE_HYPERLINK,
                    target: url.clone(),
                    external: true,
                });
                self.link_ids.insert(key, rel_id.clone());
                Ok(RegisteredLink {
                    rel_id,
                    is_internal: false,
                })
            }
            ValidatedLinkTarget::InternalPage {
                target_id,
                target_page_index,
            } => {
                validate_internal_link_target(
                    doc,
                    target_id,
                    *target_page_index,
                    EmitTarget::Pptx,
                )?;
                let key = SlideLinkKey::InternalSlide(*target_page_index);
                if let Some(existing) = self.link_ids.get(&key) {
                    return Ok(RegisteredLink {
                        rel_id: existing.clone(),
                        is_internal: true,
                    });
                }
                let rel_id = self.alloc_rel_id()?;
                let target_part = format!("slide{}.xml", target_page_index + 1);
                self.rels.push(SlideRelEntry {
                    id: rel_id.clone(),
                    rel_type: REL_TYPE_SLIDE,
                    target: target_part,
                    external: false,
                });
                self.link_ids.insert(key, rel_id.clone());
                Ok(RegisteredLink {
                    rel_id,
                    is_internal: true,
                })
            }
        }
    }

    /// Registers (or reuses) a deduplicated per-slide image/media relationship targeting
    /// `../media/{media_part_name}`.
    pub(super) fn register_media(&mut self, media_part_name: &str) -> Result<String, F10Error> {
        if let Some(existing) = self.media_ids.get(media_part_name) {
            return Ok(existing.clone());
        }
        let rel_id = self.alloc_rel_id()?;
        self.rels.push(SlideRelEntry {
            id: rel_id.clone(),
            rel_type: REL_TYPE_IMAGE,
            target: format!("../media/{media_part_name}"),
            external: false,
        });
        self.media_ids
            .insert(media_part_name.to_owned(), rel_id.clone());
        Ok(rel_id)
    }

    /// Serializes `ppt/slides/_rels/slideK.xml.rels` deterministically.
    pub(super) fn write_rels_xml(&self) -> Result<Vec<u8>, F10Error> {
        let mut w = XmlWriter::new();
        w.elem("Relationships", &[("xmlns", XMLNS_RELS)], |w| {
            for rel in &self.rels {
                if rel.external {
                    w.empty(
                        "Relationship",
                        &[
                            ("Id", rel.id.as_str()),
                            ("Type", rel.rel_type),
                            ("Target", rel.target.as_str()),
                            ("TargetMode", "External"),
                        ],
                    )?;
                } else {
                    w.empty(
                        "Relationship",
                        &[
                            ("Id", rel.id.as_str()),
                            ("Type", rel.rel_type),
                            ("Target", rel.target.as_str()),
                        ],
                    )?;
                }
            }
            Ok(())
        })?;
        w.finish()
    }

    fn alloc_rel_id(&mut self) -> Result<String, F10Error> {
        let num = self.next_rel_num;
        self.next_rel_num = num.checked_add(1).ok_or_else(|| F10Error::PptxEmitFailed {
            reason: "slide relationship ID capacity exceeded".to_owned(),
        })?;
        Ok(format!("rId{num}"))
    }
}

#[cfg(test)]
mod tests {
    use indexmap::IndexMap;

    use crate::compiler::emit::PptxOptions;
    use crate::compiler::emit::pptx::context::{SlideContext, ValidatedFontMap};
    use crate::error::ErrorCode;

    #[test]
    fn validated_font_map_normalizes_and_rejects_invalid_entries() {
        let mut map = IndexMap::new();
        map.insert("Instrument Sans".to_owned(), "Arial".to_owned());
        map.insert("JetBrains Mono".to_owned(), "Consolas".to_owned());
        let parsed = ValidatedFontMap::parse(&PptxOptions { font_map: map }).unwrap();
        assert_eq!(parsed.resolve("instrument sans"), "Arial");
        assert_eq!(parsed.resolve("INSTRUMENT SANS"), "Arial");
        assert_eq!(parsed.resolve("Newsreader"), "Newsreader");

        // Case-insensitive duplicate key.
        let mut dup = IndexMap::new();
        dup.insert("Instrument Sans".to_owned(), "Arial".to_owned());
        dup.insert("instrument sans".to_owned(), "Calibri".to_owned());
        let err = ValidatedFontMap::parse(&PptxOptions { font_map: dup }).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidPptxOptions);
        assert_eq!(err.ast_path(), None);

        // Blank, control char, and XML 1.0 non-characters.
        for (k, v) in [
            ("", "Arial"),
            ("   ", "Arial"),
            ("Instrument Sans", ""),
            ("Instrument Sans", "  \t "),
            ("Bad\x00Font", "Arial"),
            ("Instrument Sans", "Bad\nTarget"),
            ("Bad\u{FFFE}Font", "Arial"),
            ("Instrument Sans", "Bad\u{FFFF}Target"),
        ] {
            let mut bad = IndexMap::new();
            bad.insert(k.to_owned(), v.to_owned());
            let err = ValidatedFontMap::parse(&PptxOptions { font_map: bad }).unwrap_err();
            assert_eq!(
                err.code(),
                ErrorCode::InvalidPptxOptions,
                "for ({k:?}, {v:?})"
            );
            assert_eq!(err.ast_path(), None);
        }
    }

    #[test]
    fn slide_context_allocates_monotonic_ids_and_layout_rel() {
        let mut ctx = SlideContext::new();
        assert_eq!(ctx.next_shape_id().unwrap(), 2);
        assert_eq!(ctx.next_shape_id().unwrap(), 3);
        let media_a = ctx.register_media("image1.png").unwrap();
        let media_a_dup = ctx.register_media("image1.png").unwrap();
        let media_b = ctx.register_media("image2.svg").unwrap();
        assert_eq!(media_a, "rId2");
        assert_eq!(media_a_dup, "rId2");
        assert_eq!(media_b, "rId3");
        let rels_xml = String::from_utf8(ctx.write_rels_xml().unwrap()).unwrap();
        assert!(rels_xml.contains(r#"Id="rId1""#));
        assert!(rels_xml.contains(r#"Target="../slideLayouts/slideLayout1.xml""#));
        assert!(rels_xml.contains(
            r#"Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image1.png""#
        ));
        assert!(rels_xml.contains(
            r#"Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image2.svg""#
        ));
        assert_eq!(rels_xml.matches("../media/image1.png").count(), 1);
    }
}
