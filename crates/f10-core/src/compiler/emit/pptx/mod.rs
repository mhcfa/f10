//! Pass 4 deterministic pure-Rust OOXML (`.pptx`) emitter.
//!
//! Strict unidirectional DAG:
//! - Layer 0: `zip`, `xml`, `units`
//! - Layer 1: `style`, `context`
//! - Layer 2: `text`
//! - Layer 3: `chart`, `image`, `table`
//! - Layer 4: `slide`
//! - Layer 5: `mod` (OPC assembly & orchestrator)

mod chart;
mod context;
mod image;
mod slide;
mod style;
mod table;
mod text;
mod units;
mod xml;
mod zip;

use indexmap::IndexSet;

use crate::compiler::bind::{BoundDocument, BoundTheme};
use crate::compiler::emit::PptxOptions;
use crate::compiler::emit::common::{SharedTextShaper, validate_document_pages};
use crate::compiler::emit::pptx::context::{REL_TYPE_SLIDE, REL_TYPE_SLIDE_LAYOUT, XMLNS_RELS};
use crate::compiler::emit::pptx::image::{MaterializedMedia, MediaRegistry};
use crate::compiler::emit::pptx::slide::{EmittedSlide, SlideEmitArgs, emit_slide};
use crate::compiler::emit::pptx::style::{format_srgb_hex, resolve_stack_primary_family};
use crate::compiler::emit::pptx::units::Emu;
use crate::compiler::emit::pptx::xml::XmlWriter;
use crate::compiler::emit::pptx::zip::{ZipCompression, ZipWriter};
use crate::compiler::ingest::ValidatedMetadata;
use crate::compiler::layout::LaidOutDocument;
use crate::error::{EmitTarget, F10Error};
use crate::fonts::FontSet;
use crate::text::TextShaper;

pub(crate) use context::ValidatedFontMap;

const XMLNS_CONTENT_TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const XMLNS_CORE_PROPS: &str =
    "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const XMLNS_DC: &str = "http://purl.org/dc/elements/1.1/";
const XMLNS_EXT_PROPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";
const XMLNS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const XMLNS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const XMLNS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

const REL_TYPE_OFFICE_DOC: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
const REL_TYPE_CORE_PROPS: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
const REL_TYPE_EXT_PROPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties";
const REL_TYPE_SLIDE_MASTER: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster";
const REL_TYPE_THEME: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";

const CT_RELS: &str = "application/vnd.openxmlformats-package.relationships+xml";
const CT_XML: &str = "application/xml";
const CT_PNG: &str = "image/png";
const CT_JPG: &str = "image/jpeg";
const CT_SVG: &str = "image/svg+xml";
const CT_CORE_PROPS: &str = "application/vnd.openxmlformats-package.core-properties+xml";
const CT_EXT_PROPS: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";
const CT_PRESENTATION: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";
const CT_THEME: &str = "application/vnd.openxmlformats-officedocument.theme+xml";
const CT_SLIDE_MASTER: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml";
const CT_SLIDE_LAYOUT: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml";
const CT_SLIDE: &str = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";

const SLIDE_MASTER_ID: &str = "2147483648";
const SLIDE_LAYOUT_ID: &str = "2147483649";
const SLIDE_ID_BASE: u32 = 256;
const SLIDE_ID_MAX_EXCLUSIVE: u32 = 2_147_483_648;

const DEFAULT_FALLBACK_ACCENTS: [&str; 6] =
    ["2563EB", "0D9488", "D97706", "DC2626", "7C3AED", "4F46E5"];
const DEFAULT_FALLBACK_HLINK: &str = "0563C1";

/// Parses and validates `PptxOptions` once at the `CompiledDocument::emit_pptx` boundary.
pub(super) fn validate_pptx_options(options: &PptxOptions) -> Result<ValidatedFontMap, F10Error> {
    ValidatedFontMap::parse(options)
}

/// Emits a deterministic in-memory `.pptx` byte buffer from bound IR, solved layout geometry,
/// registered fonts, and validated PPTX options.
pub(super) fn emit_pptx(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    fonts: &FontSet,
    font_map: &ValidatedFontMap,
) -> Result<Vec<u8>, F10Error> {
    validate_document_pages(doc, layout, EmitTarget::Pptx)?;

    let Some(first_page) = doc.pages.first() else {
        return Err(F10Error::PptxEmitFailed {
            reason: "cannot emit PPTX for empty document".to_owned(),
        });
    };
    let first_size = first_page.size;
    for (idx, page) in doc.pages.iter().enumerate().skip(1) {
        if page.size != first_size {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "mixed page sizes are not supported in PPTX: page 1 is {} x {}, but page {} is {} x {}",
                    first_size.width(),
                    first_size.height(),
                    idx + 1,
                    page.size.width(),
                    page.size.height(),
                ),
            });
        }
    }

    let slide_w_emu = Emu::from_slide_dim_pt("slide width", first_size.width())?;
    let slide_h_emu = Emu::from_slide_dim_pt("slide height", first_size.height())?;

    let slide_count = doc.pages.len();
    let max_slides = SLIDE_ID_MAX_EXCLUSIVE - SLIDE_ID_BASE;
    if !u32::try_from(slide_count).is_ok_and(|count| count <= max_slides) {
        return Err(F10Error::PptxEmitFailed {
            reason: format!("slide count ({slide_count}) exceeds OOXML slide ID limit"),
        });
    }

    let default_theme =
        doc.themes
            .get(&doc.default_theme)
            .ok_or_else(|| F10Error::PptxEmitFailed {
                reason: format!(
                    "default theme `{}` missing during PPTX emission",
                    doc.default_theme.as_str()
                ),
            })?;

    // Emit all slides before media materialization and archive assembly so leaf/geometry errors
    // fail fast cleanly and SVG fallback dimensions reflect the exact max `draw_rect` across slides.
    let mut chart_shaper: Option<TextShaper<'_>> = None;
    let mut media_registry = MediaRegistry::new();
    let mut emitted_slides: Vec<EmittedSlide> = Vec::with_capacity(slide_count);
    for (bound_page, laid_out_page) in doc.pages.iter().zip(&layout.pages) {
        emitted_slides.push(emit_slide(SlideEmitArgs {
            doc,
            layout,
            fonts,
            font_map,
            shaper: SharedTextShaper::Lazy(&mut chart_shaper),
            media: &mut media_registry,
            bound_page,
            laid_out_page,
        })?);
    }
    let materialized_media = media_registry.materialize(doc)?;

    let mut archive = ZipWriter::new();
    archive.add_entry(
        "[Content_Types].xml",
        &build_content_types_xml(slide_count, &materialized_media)?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "_rels/.rels",
        &build_root_rels_xml()?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "docProps/core.xml",
        &build_core_props_xml(&doc.metadata)?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "docProps/app.xml",
        &build_app_props_xml(slide_count)?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "ppt/presentation.xml",
        &build_presentation_xml(slide_count, slide_w_emu, slide_h_emu)?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "ppt/_rels/presentation.xml.rels",
        &build_presentation_rels_xml(slide_count)?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "ppt/theme/theme1.xml",
        &build_theme_xml(doc, default_theme, font_map)?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "ppt/slideMasters/slideMaster1.xml",
        &build_slide_master_xml()?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        &build_slide_master_rels_xml()?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "ppt/slideLayouts/slideLayout1.xml",
        &build_slide_layout_xml()?,
        ZipCompression::Deflate,
    )?;
    archive.add_entry(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        &build_slide_layout_rels_xml()?,
        ZipCompression::Deflate,
    )?;

    for media_part in &materialized_media.parts {
        archive.add_entry(
            &media_part.archive_path,
            media_part.bytes.as_ref(),
            media_part.compression,
        )?;
    }

    for (idx, slide_parts) in emitted_slides.iter().enumerate() {
        let slide_num = idx + 1;
        archive.add_entry(
            &format!("ppt/slides/slide{slide_num}.xml"),
            &slide_parts.slide_xml,
            ZipCompression::Deflate,
        )?;
        archive.add_entry(
            &format!("ppt/slides/_rels/slide{slide_num}.xml.rels"),
            &slide_parts.rels_xml,
            ZipCompression::Deflate,
        )?;
    }

    archive.finish()
}

fn build_content_types_xml(
    slide_count: usize,
    media: &MaterializedMedia<'_>,
) -> Result<Vec<u8>, F10Error> {
    let mut w = XmlWriter::new();
    w.elem("Types", &[("xmlns", XMLNS_CONTENT_TYPES)], |w| {
        w.empty(
            "Default",
            &[("Extension", "rels"), ("ContentType", CT_RELS)],
        )?;
        w.empty("Default", &[("Extension", "xml"), ("ContentType", CT_XML)])?;
        if media.has_png {
            w.empty("Default", &[("Extension", "png"), ("ContentType", CT_PNG)])?;
        }
        if media.has_jpg {
            w.empty("Default", &[("Extension", "jpg"), ("ContentType", CT_JPG)])?;
        }
        if media.has_svg {
            w.empty("Default", &[("Extension", "svg"), ("ContentType", CT_SVG)])?;
        }
        w.empty(
            "Override",
            &[
                ("PartName", "/docProps/core.xml"),
                ("ContentType", CT_CORE_PROPS),
            ],
        )?;
        w.empty(
            "Override",
            &[
                ("PartName", "/docProps/app.xml"),
                ("ContentType", CT_EXT_PROPS),
            ],
        )?;
        w.empty(
            "Override",
            &[
                ("PartName", "/ppt/presentation.xml"),
                ("ContentType", CT_PRESENTATION),
            ],
        )?;
        w.empty(
            "Override",
            &[
                ("PartName", "/ppt/theme/theme1.xml"),
                ("ContentType", CT_THEME),
            ],
        )?;
        w.empty(
            "Override",
            &[
                ("PartName", "/ppt/slideMasters/slideMaster1.xml"),
                ("ContentType", CT_SLIDE_MASTER),
            ],
        )?;
        w.empty(
            "Override",
            &[
                ("PartName", "/ppt/slideLayouts/slideLayout1.xml"),
                ("ContentType", CT_SLIDE_LAYOUT),
            ],
        )?;
        for idx in 0..slide_count {
            let part = format!("/ppt/slides/slide{}.xml", idx + 1);
            w.empty(
                "Override",
                &[("PartName", part.as_str()), ("ContentType", CT_SLIDE)],
            )?;
        }
        Ok(())
    })?;
    w.finish()
}

fn build_root_rels_xml() -> Result<Vec<u8>, F10Error> {
    let mut w = XmlWriter::new();
    w.elem("Relationships", &[("xmlns", XMLNS_RELS)], |w| {
        w.empty(
            "Relationship",
            &[
                ("Id", "rId1"),
                ("Type", REL_TYPE_OFFICE_DOC),
                ("Target", "ppt/presentation.xml"),
            ],
        )?;
        w.empty(
            "Relationship",
            &[
                ("Id", "rId2"),
                ("Type", REL_TYPE_CORE_PROPS),
                ("Target", "docProps/core.xml"),
            ],
        )?;
        w.empty(
            "Relationship",
            &[
                ("Id", "rId3"),
                ("Type", REL_TYPE_EXT_PROPS),
                ("Target", "docProps/app.xml"),
            ],
        )
    })?;
    w.finish()
}

fn build_core_props_xml(meta: &ValidatedMetadata) -> Result<Vec<u8>, F10Error> {
    let mut w = XmlWriter::new();
    w.elem(
        "cp:coreProperties",
        &[("xmlns:cp", XMLNS_CORE_PROPS), ("xmlns:dc", XMLNS_DC)],
        |w| {
            if let Some(title) = &meta.title {
                w.text_elem("dc:title", &[], title)?;
            }
            if let Some(subject) = &meta.subject {
                w.text_elem("dc:subject", &[], subject)?;
            }
            if let Some(author) = &meta.author
                && !author.is_empty()
            {
                w.text_elem("dc:creator", &[], author)?;
            }
            let keywords: Vec<&str> = meta
                .keywords
                .iter()
                .map(String::as_str)
                .filter(|kw| !kw.is_empty())
                .collect();
            if !keywords.is_empty() {
                w.text_elem("cp:keywords", &[], &keywords.join(", "))?;
            }
            Ok(())
        },
    )?;
    w.finish()
}

fn build_app_props_xml(slide_count: usize) -> Result<Vec<u8>, F10Error> {
    let slides_str = slide_count.to_string();
    let mut w = XmlWriter::new();
    // ECMA-376 CT_Properties XSD sequence: `Slides` precedes `Application`.
    w.elem("Properties", &[("xmlns", XMLNS_EXT_PROPS)], |w| {
        w.text_elem("Slides", &[], &slides_str)?;
        w.text_elem("Application", &[], "f10")
    })?;
    w.finish()
}

fn build_presentation_xml(
    slide_count: usize,
    slide_w_emu: Emu,
    slide_h_emu: Emu,
) -> Result<Vec<u8>, F10Error> {
    let max_slides = SLIDE_ID_MAX_EXCLUSIVE - SLIDE_ID_BASE;
    if !u32::try_from(slide_count).is_ok_and(|count| count <= max_slides) {
        return Err(F10Error::PptxEmitFailed {
            reason: format!("slide count ({slide_count}) exceeds OOXML slide ID limit"),
        });
    }
    let cx = slide_w_emu.to_string();
    let cy = slide_h_emu.to_string();
    let mut w = XmlWriter::new();
    // Strict ECMA-376 CT_Presentation XSD sequence:
    // sldMasterIdLst -> sldIdLst -> sldSz -> notesSz -> defaultTextStyle.
    w.elem(
        "p:presentation",
        &[
            ("xmlns:a", XMLNS_A),
            ("xmlns:r", XMLNS_R),
            ("xmlns:p", XMLNS_P),
        ],
        |w| {
            w.elem("p:sldMasterIdLst", &[], |w| {
                w.empty(
                    "p:sldMasterId",
                    &[("id", SLIDE_MASTER_ID), ("r:id", "rId1")],
                )
            })?;
            w.elem("p:sldIdLst", &[], |w| {
                for idx in 0..slide_count {
                    let idx_u32 = u32::try_from(idx).map_err(|_| F10Error::PptxEmitFailed {
                        reason: format!("slide index {idx} exceeds u32"),
                    })?;
                    let sld_id = SLIDE_ID_BASE
                        .checked_add(idx_u32)
                        .filter(|&id| id < SLIDE_ID_MAX_EXCLUSIVE)
                        .ok_or_else(|| F10Error::PptxEmitFailed {
                            reason: format!("slide ID for slide {} exceeds OOXML limit", idx + 1),
                        })?;
                    let id_str = sld_id.to_string();
                    let rid_str = format!("rId{}", idx + 2);
                    w.empty(
                        "p:sldId",
                        &[("id", id_str.as_str()), ("r:id", rid_str.as_str())],
                    )?;
                }
                Ok(())
            })?;
            w.empty("p:sldSz", &[("cx", cx.as_str()), ("cy", cy.as_str())])?;
            w.empty("p:notesSz", &[("cx", "6858000"), ("cy", "9144000")])?;
            w.empty("p:defaultTextStyle", &[])
        },
    )?;
    w.finish()
}

fn build_presentation_rels_xml(slide_count: usize) -> Result<Vec<u8>, F10Error> {
    let mut w = XmlWriter::new();
    w.elem("Relationships", &[("xmlns", XMLNS_RELS)], |w| {
        w.empty(
            "Relationship",
            &[
                ("Id", "rId1"),
                ("Type", REL_TYPE_SLIDE_MASTER),
                ("Target", "slideMasters/slideMaster1.xml"),
            ],
        )?;
        for idx in 0..slide_count {
            let rid = format!("rId{}", idx + 2);
            let target = format!("slides/slide{}.xml", idx + 1);
            w.empty(
                "Relationship",
                &[
                    ("Id", rid.as_str()),
                    ("Type", REL_TYPE_SLIDE),
                    ("Target", target.as_str()),
                ],
            )?;
        }
        Ok(())
    })?;
    w.finish()
}

fn build_theme_xml(
    doc: &BoundDocument,
    default_theme: &BoundTheme,
    font_map: &ValidatedFontMap,
) -> Result<Vec<u8>, F10Error> {
    let mut accent_candidates: IndexSet<String> = IndexSet::new();
    if let Some(chart_theme) = &default_theme.chart {
        for &color in &chart_theme.series {
            accent_candidates.insert(format_srgb_hex(color));
        }
    }
    for &color in default_theme.colors.values() {
        accent_candidates.insert(format_srgb_hex(color));
    }
    let has_theme_accent = !accent_candidates.is_empty();
    for fallback in DEFAULT_FALLBACK_ACCENTS {
        accent_candidates.insert(fallback.to_owned());
    }
    let accents: Vec<String> = accent_candidates.into_iter().take(6).collect();
    let [accent1, accent2, accent3, accent4, accent5, accent6]: [String; 6] =
        accents.try_into().map_err(|_| F10Error::PptxEmitFailed {
            reason: "theme accent palette must contain 6 entries".to_owned(),
        })?;

    let hlink_hex = default_theme
        .text_styles
        .values()
        .find_map(|style| style.link_color)
        .map(format_srgb_hex)
        .unwrap_or_else(|| {
            if has_theme_accent {
                accent1.clone()
            } else {
                DEFAULT_FALLBACK_HLINK.to_owned()
            }
        });

    let mut font_stacks = default_theme.fonts.values().copied();
    let major_font = match font_stacks.next() {
        Some(stack_id) => resolve_stack_primary_family(doc, stack_id, font_map)?,
        None => "Calibri",
    };
    let minor_font = match font_stacks.next() {
        Some(stack_id) => resolve_stack_primary_family(doc, stack_id, font_map)?,
        None => major_font,
    };

    let mut w = XmlWriter::new();
    w.elem("a:theme", &[("xmlns:a", XMLNS_A), ("name", "f10")], |w| {
        w.elem("a:themeElements", &[], |w| {
            w.elem("a:clrScheme", &[("name", "f10")], |w| {
                write_theme_srgb(w, "a:dk1", "000000")?;
                write_theme_srgb(w, "a:lt1", "FFFFFF")?;
                write_theme_srgb(w, "a:dk2", "1F2937")?;
                write_theme_srgb(w, "a:lt2", "F3F4F6")?;
                write_theme_srgb(w, "a:accent1", &accent1)?;
                write_theme_srgb(w, "a:accent2", &accent2)?;
                write_theme_srgb(w, "a:accent3", &accent3)?;
                write_theme_srgb(w, "a:accent4", &accent4)?;
                write_theme_srgb(w, "a:accent5", &accent5)?;
                write_theme_srgb(w, "a:accent6", &accent6)?;
                write_theme_srgb(w, "a:hlink", &hlink_hex)?;
                write_theme_srgb(w, "a:folHlink", &hlink_hex)
            })?;
            w.elem("a:fontScheme", &[("name", "f10")], |w| {
                w.elem("a:majorFont", &[], |w| {
                    w.empty("a:latin", &[("typeface", major_font)])?;
                    w.empty("a:ea", &[("typeface", "")])?;
                    w.empty("a:cs", &[("typeface", "")])
                })?;
                w.elem("a:minorFont", &[], |w| {
                    w.empty("a:latin", &[("typeface", minor_font)])?;
                    w.empty("a:ea", &[("typeface", "")])?;
                    w.empty("a:cs", &[("typeface", "")])
                })
            })?;
            // ECMA-376 requires at least 3 entries in each `<a:fmtScheme>` list.
            w.elem("a:fmtScheme", &[("name", "f10")], |w| {
                w.elem("a:fillStyleLst", &[], |w| {
                    for _ in 0..3 {
                        w.elem("a:solidFill", &[], |w| {
                            w.empty("a:schemeClr", &[("val", "phClr")])
                        })?;
                    }
                    Ok(())
                })?;
                w.elem("a:lnStyleLst", &[], |w| {
                    for width in ["6350", "12700", "19050"] {
                        w.elem("a:ln", &[("w", width), ("cap", "flat")], |w| {
                            w.elem("a:solidFill", &[], |w| {
                                w.empty("a:schemeClr", &[("val", "phClr")])
                            })?;
                            w.empty("a:prstDash", &[("val", "solid")])
                        })?;
                    }
                    Ok(())
                })?;
                w.elem("a:effectStyleLst", &[], |w| {
                    for _ in 0..3 {
                        w.elem("a:effectStyle", &[], |w| w.empty("a:effectLst", &[]))?;
                    }
                    Ok(())
                })?;
                w.elem("a:bgFillStyleLst", &[], |w| {
                    for _ in 0..3 {
                        w.elem("a:solidFill", &[], |w| {
                            w.empty("a:schemeClr", &[("val", "phClr")])
                        })?;
                    }
                    Ok(())
                })
            })
        })?;
        w.empty("a:objectDefaults", &[])?;
        w.empty("a:extraClrSchemeLst", &[])
    })?;
    w.finish()
}

fn write_theme_srgb(w: &mut XmlWriter, slot: &'static str, hex: &str) -> Result<(), F10Error> {
    w.elem(slot, &[], |w| w.empty("a:srgbClr", &[("val", hex)]))
}

fn build_slide_master_xml() -> Result<Vec<u8>, F10Error> {
    let mut w = XmlWriter::new();
    w.elem(
        "p:sldMaster",
        &[
            ("xmlns:a", XMLNS_A),
            ("xmlns:r", XMLNS_R),
            ("xmlns:p", XMLNS_P),
        ],
        |w| {
            w.elem("p:cSld", &[], |w| {
                w.elem("p:bg", &[], |w| {
                    w.elem("p:bgPr", &[], |w| {
                        w.elem("a:solidFill", &[], |w| {
                            w.empty("a:srgbClr", &[("val", "FFFFFF")])
                        })?;
                        w.empty("a:effectLst", &[])
                    })
                })?;
                w.elem("p:spTree", &[], |w| {
                    w.elem("p:nvGrpSpPr", &[], |w| {
                        w.empty("p:cNvPr", &[("id", "1"), ("name", "")])?;
                        w.empty("p:cNvGrpSpPr", &[])?;
                        w.empty("p:nvPr", &[])
                    })?;
                    w.elem("p:grpSpPr", &[], |w| {
                        w.elem("a:xfrm", &[], |w| {
                            w.empty("a:off", &[("x", "0"), ("y", "0")])?;
                            w.empty("a:ext", &[("cx", "0"), ("cy", "0")])?;
                            w.empty("a:chOff", &[("x", "0"), ("y", "0")])?;
                            w.empty("a:chExt", &[("cx", "0"), ("cy", "0")])
                        })
                    })
                })
            })?;
            w.empty(
                "p:clrMap",
                &[
                    ("bg1", "lt1"),
                    ("tx1", "dk1"),
                    ("bg2", "lt2"),
                    ("tx2", "dk2"),
                    ("accent1", "accent1"),
                    ("accent2", "accent2"),
                    ("accent3", "accent3"),
                    ("accent4", "accent4"),
                    ("accent5", "accent5"),
                    ("accent6", "accent6"),
                    ("hlink", "hlink"),
                    ("folHlink", "folHlink"),
                ],
            )?;
            w.elem("p:sldLayoutIdLst", &[], |w| {
                w.empty(
                    "p:sldLayoutId",
                    &[("id", SLIDE_LAYOUT_ID), ("r:id", "rId1")],
                )
            })?;
            w.elem("p:txStyles", &[], |w| {
                w.empty("p:titleStyle", &[])?;
                w.empty("p:bodyStyle", &[])?;
                w.empty("p:otherStyle", &[])
            })
        },
    )?;
    w.finish()
}

fn build_slide_master_rels_xml() -> Result<Vec<u8>, F10Error> {
    let mut w = XmlWriter::new();
    w.elem("Relationships", &[("xmlns", XMLNS_RELS)], |w| {
        w.empty(
            "Relationship",
            &[
                ("Id", "rId1"),
                ("Type", REL_TYPE_SLIDE_LAYOUT),
                ("Target", "../slideLayouts/slideLayout1.xml"),
            ],
        )?;
        w.empty(
            "Relationship",
            &[
                ("Id", "rId2"),
                ("Type", REL_TYPE_THEME),
                ("Target", "../theme/theme1.xml"),
            ],
        )
    })?;
    w.finish()
}

fn build_slide_layout_xml() -> Result<Vec<u8>, F10Error> {
    let mut w = XmlWriter::new();
    w.elem(
        "p:sldLayout",
        &[
            ("xmlns:a", XMLNS_A),
            ("xmlns:r", XMLNS_R),
            ("xmlns:p", XMLNS_P),
            ("type", "blank"),
            ("preserve", "1"),
        ],
        |w| {
            w.elem("p:cSld", &[("name", "Blank")], |w| {
                w.elem("p:spTree", &[], |w| {
                    w.elem("p:nvGrpSpPr", &[], |w| {
                        w.empty("p:cNvPr", &[("id", "1"), ("name", "")])?;
                        w.empty("p:cNvGrpSpPr", &[])?;
                        w.empty("p:nvPr", &[])
                    })?;
                    w.elem("p:grpSpPr", &[], |w| {
                        w.elem("a:xfrm", &[], |w| {
                            w.empty("a:off", &[("x", "0"), ("y", "0")])?;
                            w.empty("a:ext", &[("cx", "0"), ("cy", "0")])?;
                            w.empty("a:chOff", &[("x", "0"), ("y", "0")])?;
                            w.empty("a:chExt", &[("cx", "0"), ("cy", "0")])
                        })
                    })
                })
            })?;
            w.elem("p:clrMapOvr", &[], |w| w.empty("a:masterClrMapping", &[]))
        },
    )?;
    w.finish()
}

fn build_slide_layout_rels_xml() -> Result<Vec<u8>, F10Error> {
    let mut w = XmlWriter::new();
    w.elem("Relationships", &[("xmlns", XMLNS_RELS)], |w| {
        w.empty(
            "Relationship",
            &[
                ("Id", "rId1"),
                ("Type", REL_TYPE_SLIDE_MASTER),
                ("Target", "../slideMasters/slideMaster1.xml"),
            ],
        )
    })?;
    w.finish()
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use f10_fonts::DEFAULT_LATIN_FONTS;
    use flate2::read::DeflateDecoder;
    use indexmap::IndexMap;
    use serde_json::json;

    use crate::compiler::bind::{BoundTheme, bind_document};
    use crate::compiler::emit::PptxOptions;
    use crate::compiler::emit::pptx::units::Emu;
    use crate::compiler::emit::pptx::{
        SLIDE_ID_BASE, SLIDE_ID_MAX_EXCLUSIVE, build_presentation_xml, build_theme_xml, emit_pptx,
        validate_pptx_options,
    };
    use crate::compiler::ingest::ingest_json;
    use crate::compiler::layout::layout_document;
    use crate::error::ErrorCode;
    use crate::fonts::FontSet;
    use crate::images::ImageAssets;

    fn latin_fonts() -> FontSet {
        let mut fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }
        fonts
    }

    fn extract_zip_entry(zip_bytes: &[u8], target_name: &str) -> String {
        let eocd = zip_bytes.len() - 22;
        let count = u16::from_le_bytes([zip_bytes[eocd + 10], zip_bytes[eocd + 11]]);
        let mut cursor = u32::from_le_bytes([
            zip_bytes[eocd + 16],
            zip_bytes[eocd + 17],
            zip_bytes[eocd + 18],
            zip_bytes[eocd + 19],
        ]) as usize;
        for _ in 0..count {
            let method = u16::from_le_bytes([zip_bytes[cursor + 10], zip_bytes[cursor + 11]]);
            let comp_size = u32::from_le_bytes([
                zip_bytes[cursor + 20],
                zip_bytes[cursor + 21],
                zip_bytes[cursor + 22],
                zip_bytes[cursor + 23],
            ]) as usize;
            let name_len =
                u16::from_le_bytes([zip_bytes[cursor + 28], zip_bytes[cursor + 29]]) as usize;
            let local_off = u32::from_le_bytes([
                zip_bytes[cursor + 42],
                zip_bytes[cursor + 43],
                zip_bytes[cursor + 44],
                zip_bytes[cursor + 45],
            ]) as usize;
            let name =
                std::str::from_utf8(&zip_bytes[cursor + 46..cursor + 46 + name_len]).unwrap();
            cursor += 46 + name_len;
            if name == target_name {
                let l_name_len =
                    u16::from_le_bytes([zip_bytes[local_off + 26], zip_bytes[local_off + 27]])
                        as usize;
                let payload = &zip_bytes
                    [local_off + 30 + l_name_len..local_off + 30 + l_name_len + comp_size];
                if method == 0 {
                    return String::from_utf8(payload.to_vec()).unwrap();
                }
                let mut dec = DeflateDecoder::new(payload);
                let mut out = String::new();
                dec.read_to_string(&mut out).unwrap();
                return out;
            }
        }
        panic!("missing ZIP entry `{target_name}`");
    }

    #[test]
    fn emit_pptx_validates_zero_pages_and_bound_layout_count_mismatch() {
        let fonts = latin_fonts();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{ "type": "page" }]
        });
        let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
        let mut bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
        let mut laid_out = layout_document(&bound, &fonts).unwrap().layout;
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();

        // Bound/layout page count mismatch fails fast with PptxEmitFailed.
        laid_out.pages.clear();
        let mismatch = emit_pptx(&bound, &laid_out, &fonts, &font_map).unwrap_err();
        assert_eq!(mismatch.code(), ErrorCode::PptxEmitFailed);
        assert!(mismatch.to_string().contains("does not match"));

        // Zero pages fails fast with PptxEmitFailed.
        bound.pages.clear();
        let zero = emit_pptx(&bound, &laid_out, &fonts, &font_map).unwrap_err();
        assert_eq!(zero.code(), ErrorCode::PptxEmitFailed);
        assert!(zero.to_string().contains("zero pages"));
    }

    #[test]
    fn degenerate_uniform_stroke_emits_solid_fill_and_blocks_box_text_merge() {
        let fonts = latin_fonts();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": {
                        "ink": "#111827",
                        "red": "#cc0000",
                        "redAlpha": "#cc000080",
                        "surface": "#f3f4f6"
                    },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [
                // Page 1: childless box without fill + degenerate uniform stroke (weight 12pt >= height 10pt).
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 20.0,
                        "height": 10.0,
                        "stroke": {
                            "top": { "weight": 12.0, "color": "red" },
                            "right": { "weight": 12.0, "color": "red" },
                            "bottom": { "weight": 12.0, "color": "red" },
                            "left": { "weight": 12.0, "color": "red" }
                        }
                    }
                },
                // Page 2: box -> text with degenerate uniform stroke refuses merge.
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 100.0,
                        "height": 10.0,
                        "fill": { "type": "solid", "color": "surface" },
                        "stroke": {
                            "top": { "weight": 12.0, "color": "red" },
                            "right": { "weight": 12.0, "color": "red" },
                            "bottom": { "weight": 12.0, "color": "red" },
                            "left": { "weight": 12.0, "color": "red" }
                        },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Unmerged" }]
                        }
                    }
                },
                // Page 3: childless box WITH fill + semi-transparent degenerate stroke preserves fill-then-stroke paint order.
                {
                    "type": "page",
                    "root": {
                        "type": "box",
                        "width": 20.0,
                        "height": 10.0,
                        "fill": { "type": "solid", "color": "surface" },
                        "stroke": {
                            "top": { "weight": 12.0, "color": "redAlpha" },
                            "right": { "weight": 12.0, "color": "redAlpha" },
                            "bottom": { "weight": 12.0, "color": "redAlpha" },
                            "left": { "weight": 12.0, "color": "redAlpha" }
                        }
                    }
                }
            ]
        });

        let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
        let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
        let layout = layout_document(&bound, &fonts).unwrap().layout;
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();
        let pptx = emit_pptx(&bound, &layout, &fonts, &font_map).unwrap();

        // Page 1: single solid-filled <p:sp> of CC0000 with <a:ln><a:noFill/></a:ln>.
        let slide1 = extract_zip_entry(&pptx, "ppt/slides/slide1.xml");
        assert_eq!(slide1.matches("<p:sp>").count(), 1);
        assert!(slide1.contains("<a:solidFill><a:srgbClr val=\"CC0000\"/></a:solidFill>"));
        assert!(slide1.contains("<a:ln><a:noFill/></a:ln>"));

        // Page 2: unmerged (fill bg + standalone text + degenerate solid fill after child = 3 shapes).
        let slide2 = extract_zip_entry(&pptx, "ppt/slides/slide2.xml");
        assert_eq!(slide2.matches("<p:sp>").count(), 3);
        assert!(slide2.contains("<p:cNvSpPr txBox=\"1\"/>"));
        assert!(slide2.contains("<a:t>Unmerged</a:t>"));

        // Page 3: fill shape emitted BEFORE translucent degenerate stroke shape (matching PDF paint order).
        let slide3 = extract_zip_entry(&pptx, "ppt/slides/slide3.xml");
        assert_eq!(slide3.matches("<p:sp>").count(), 2);
        let fill_pos = slide3
            .find("<a:solidFill><a:srgbClr val=\"F3F4F6\"/></a:solidFill>")
            .expect("expected box fill shape on slide 3");
        let stroke_pos = slide3
            .find("<a:solidFill><a:srgbClr val=\"CC0000\"><a:alpha val=\"50196\"/></a:srgbClr></a:solidFill>")
            .expect("expected translucent degenerate stroke shape on slide 3");
        assert!(
            fill_pos < stroke_pos,
            "box fill must be painted before degenerate stroke"
        );
    }

    #[test]
    fn theme_seeding_falls_back_to_0563c1_and_calibri_when_theme_maps_empty() {
        let fonts = latin_fonts();
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{ "type": "page" }]
        });
        let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
        let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
        let empty_theme = BoundTheme {
            colors: IndexMap::new(),
            fonts: IndexMap::new(),
            text_styles: IndexMap::new(),
            table_styles: IndexMap::new(),
            chart: None,
        };
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();
        let xml =
            String::from_utf8(build_theme_xml(&bound, &empty_theme, &font_map).unwrap()).unwrap();
        assert!(xml.contains("<a:hlink><a:srgbClr val=\"0563C1\"/></a:hlink>"));
        assert!(xml.contains("<a:majorFont><a:latin typeface=\"Calibri\"/>"));
        assert!(xml.contains("<a:minorFont><a:latin typeface=\"Calibri\"/>"));
    }

    #[test]
    fn build_presentation_xml_rejects_slide_id_overflow() {
        let w = Emu::from_slide_dim_pt(
            "slide width",
            crate::geometry::Pt::new("width", 960.0).unwrap(),
        )
        .unwrap();
        let h = Emu::from_slide_dim_pt(
            "slide height",
            crate::geometry::Pt::new("height", 540.0).unwrap(),
        )
        .unwrap();
        let too_many = usize::try_from(SLIDE_ID_MAX_EXCLUSIVE - SLIDE_ID_BASE).unwrap() + 1;
        let err = build_presentation_xml(too_many, w, h).unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert!(err.to_string().contains("slide ID limit"));
    }

    #[test]
    fn emit_pptx_rejects_missing_image_asset_and_image_layout_kind_mismatch() {
        use crate::compiler::bind::{BoundNode, ImageAssetId};
        use crate::compiler::layout::LaidOutNodeKind;
        use crate::test_support::image_fixtures::make_png_rgb;

        let fonts = latin_fonts();
        let mut images = ImageAssets::new();
        images.insert("photo", make_png_rgb(16, 12));

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 160.0,
                    "height": 120.0,
                    "radius": 12.0,
                    "clip": true,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "photo", "fit": "cover" }
                }
            }]
        });

        let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
        let bound = bind_document(&validated, &fonts, &images).unwrap();
        let layout = layout_document(&bound, &fonts).unwrap().layout;
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();

        let img_idx = bound
            .nodes()
            .iter()
            .position(|n| matches!(n.kind, BoundNode::Image(_)))
            .unwrap();

        // 1. Out-of-bounds ImageAssetId -> PptxEmitFailed with ast_path() == None.
        let mut missing_asset = bound.clone();
        if let BoundNode::Image(ref mut img) = missing_asset.nodes_mut()[img_idx].kind {
            img.asset_id = ImageAssetId::new(999);
        }
        let err = emit_pptx(&missing_asset, &layout, &fonts, &font_map).unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert_eq!(err.ast_path(), None);
        assert!(err.to_string().contains("missing bound image asset"));

        // 2. Layout kind mismatch inside rounded-clipped box->image check -> PptxEmitFailed.
        let mut bad_layout = layout.clone();
        bad_layout.nodes_mut()[img_idx].kind = LaidOutNodeKind::Rule;
        let err = emit_pptx(&bound, &bad_layout, &fonts, &font_map).unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert_eq!(err.ast_path(), None);
        assert!(err.to_string().contains("layout kind mismatch"));

        // 3. Layout kind mismatch on standalone unclipped BoundNode::Image -> PptxEmitFailed.
        let mut unclipped = bound.clone();
        if let BoundNode::Box(ref mut b) = unclipped.nodes_mut()[0].kind {
            b.clip = false;
        }
        let err = emit_pptx(&unclipped, &bad_layout, &fonts, &font_map).unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert_eq!(err.ast_path(), None);
        assert!(err.to_string().contains("layout kind mismatch"));
    }

    #[test]
    fn degenerate_uniform_stroke_blocks_rounded_clipped_box_image() {
        use crate::compiler::bind::{BoundBoxStroke, BoundNode};
        use crate::compiler::layout::LaidOutNodeKind;
        use crate::geometry::{Point, Pt, Rect, Size};
        use crate::test_support::image_fixtures::make_png_rgb;

        let fonts = latin_fonts();
        let mut images = ImageAssets::new();
        images.insert("photo", make_png_rgb(20, 10));

        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "surface": "#f3f4f6", "red": "#cc0000", "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": {
                    "type": "box",
                    "width": 40.0,
                    "height": 40.0,
                    "radius": 12.0,
                    "clip": true,
                    "fill": { "type": "solid", "color": "surface" },
                    "stroke": {
                        "top": { "weight": 4.0, "color": "red" },
                        "right": { "weight": 4.0, "color": "red" },
                        "bottom": { "weight": 4.0, "color": "red" },
                        "left": { "weight": 4.0, "color": "red" }
                    },
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "photo", "fit": "cover" }
                }
            }]
        });

        let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
        let mut bound = bind_document(&validated, &fonts, &images).unwrap();
        let mut layout = layout_document(&bound, &fonts).unwrap().layout;
        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();

        // Mutate stroke weight to degenerate (`40.0 >= width`) while keeping a positive child rect
        // matching `inner_rect` so the degenerate uniform stroke guardrail itself is falsifiably tested.
        if let BoundNode::Box(ref mut b) = bound.nodes_mut()[0].kind
            && let Some(BoundBoxStroke::Uniform(ref mut side)) = b.stroke
        {
            side.weight = Pt::new("w", 40.0).unwrap();
        }
        let inner = Rect::from_origin_size(
            Point {
                x: Pt::new("x", 4.0).unwrap(),
                y: Pt::new("y", 4.0).unwrap(),
            },
            Size::new(Pt::new("w", 32.0).unwrap(), Pt::new("h", 32.0).unwrap()).unwrap(),
        );
        layout.nodes_mut()[0].kind = LaidOutNodeKind::Box { inner_rect: inner };

        let pptx = emit_pptx(&bound, &layout, &fonts, &font_map).unwrap();
        let slide1 = extract_zip_entry(&pptx, "ppt/slides/slide1.xml");
        // Degenerate path emits fill `<p:sp>` -> unrounded `<p:pic>` (`prst="rect"`) -> degenerate solid `<p:sp>`.
        assert_eq!(slide1.matches("<p:sp>").count(), 2);
        assert_eq!(slide1.matches("<p:pic>").count(), 1);
        let pic_start = slide1.find("<p:pic>").unwrap();
        let pic_end = slide1.find("</p:pic>").unwrap();
        let pic_xml = &slide1[pic_start..pic_end];
        assert!(
            pic_xml.contains(r#"<a:prstGeom prst="rect">"#),
            "degenerate uniform stroke must block rounded <p:pic>, got: {pic_xml}"
        );
    }
}
