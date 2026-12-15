//! Pure-Rust OOXML (`.pptx`) ZIP, XML 1.0, OPC, relationship, ID-floor, numeric-bound, and XSD
//! sequence inspector shared by unit and integration tests.

use std::io::Read as _;

use flate2::read::DeflateDecoder;
use indexmap::{IndexMap, IndexSet};

const LOCAL_FILE_HEADER_SIG: u32 = 0x0403_4B50;
const CENTRAL_DIR_HEADER_SIG: u32 = 0x0201_4B50;
const END_OF_CENTRAL_DIR_SIG: u32 = 0x0605_4B50;
const FIXED_DOS_TIME: u16 = 0x0000;
const FIXED_DOS_DATE: u16 = 0x0021;
const FIXED_UNIX_EXTERNAL_ATTR: u32 = 0o100_644_u32 << 16;
const ZIP_FLAG_DATA_DESCRIPTOR: u16 = 0x0008;
const ZIP_FLAG_UTF8: u16 = 0x0800;
const MAX_COORD_EMU: i64 = 27_273_042_329_600;
const MAX_COORD32_EMU: i64 = i32::MAX as i64;
const MAX_LINE_WIDTH_EMU: i64 = 20_116_800;

/// Parsed ZIP entry metadata and decompressed raw bytes.
#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    pub flags: u16,
    pub method: u16,
    pub dos_time: u16,
    pub dos_date: u16,
    pub external_attr: u32,
    pub crc32: u32,
    pub data: Vec<u8>,
}

/// Parsed `<p:grpSpPr><a:xfrm>` outer and child coordinate frame in EMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupXfrm {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
    pub ch_x: i64,
    pub ch_y: i64,
    pub ch_cx: i64,
    pub ch_cy: i64,
}

/// Minimal strict XML 1.0 DOM node.
#[derive(Debug, Clone)]
pub enum XmlNode {
    Element(XmlElement),
    Text(String),
}

/// Minimal strict XML 1.0 DOM element.
#[derive(Debug, Clone)]
pub struct XmlElement {
    pub name: String,
    pub attrs: IndexMap<String, String>,
    pub children: Vec<XmlNode>,
}

impl XmlElement {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).map(String::as_str)
    }

    pub fn child(&self, name: &str) -> Option<&XmlElement> {
        self.children.iter().find_map(|node| match node {
            XmlNode::Element(el) if el.name == name => Some(el),
            XmlNode::Element(_) | XmlNode::Text(_) => None,
        })
    }

    pub fn child_elements(&self) -> Vec<&XmlElement> {
        self.children
            .iter()
            .filter_map(|node| match node {
                XmlNode::Element(el) => Some(el),
                XmlNode::Text(_) => None,
            })
            .collect()
    }

    pub fn children_named(&self, name: &str) -> Vec<&XmlElement> {
        self.children
            .iter()
            .filter_map(|node| match node {
                XmlNode::Element(el) if el.name == name => Some(el),
                XmlNode::Element(_) | XmlNode::Text(_) => None,
            })
            .collect()
    }

    pub fn descendants_named<'a>(&'a self, name: &str) -> Vec<&'a XmlElement> {
        let mut out = Vec::new();
        self.collect_descendants(name, &mut out);
        out
    }

    fn collect_descendants<'a>(&'a self, name: &str, out: &mut Vec<&'a XmlElement>) {
        for node in &self.children {
            if let XmlNode::Element(el) = node {
                if el.name == name {
                    out.push(el);
                }
                el.collect_descendants(name, out);
            }
        }
    }

    pub fn text_content(&self) -> String {
        let mut out = String::new();
        self.collect_text(&mut out);
        out
    }

    pub fn sp_pr_xfrm(&self) -> Result<(i64, i64, i64, i64), String> {
        let xfrm = self
            .child("p:spPr")
            .and_then(|sp| sp.child("a:xfrm"))
            .ok_or_else(|| format!("<{}> missing p:spPr/a:xfrm", self.name))?;
        let off = xfrm
            .child("a:off")
            .ok_or_else(|| "p:spPr/a:xfrm missing a:off".to_owned())?;
        let ext = xfrm
            .child("a:ext")
            .ok_or_else(|| "p:spPr/a:xfrm missing a:ext".to_owned())?;
        Ok((
            parse_i64_attr(off, "x", "p:spPr/a:xfrm/a:off")?,
            parse_i64_attr(off, "y", "p:spPr/a:xfrm/a:off")?,
            parse_i64_attr(ext, "cx", "p:spPr/a:xfrm/a:ext")?,
            parse_i64_attr(ext, "cy", "p:spPr/a:xfrm/a:ext")?,
        ))
    }

    pub fn sp_pr_xfrm_flips(&self) -> Result<(bool, bool), String> {
        let xfrm = self
            .child("p:spPr")
            .and_then(|sp| sp.child("a:xfrm"))
            .ok_or_else(|| format!("<{}> missing p:spPr/a:xfrm", self.name))?;
        let flip_h = parse_bool_attr(xfrm.attr("flipH"), "flipH")?;
        let flip_v = parse_bool_attr(xfrm.attr("flipV"), "flipV")?;
        Ok((flip_h, flip_v))
    }

    pub fn grp_sp_xfrm(&self) -> Result<GroupXfrm, String> {
        let xfrm = self
            .child("p:grpSpPr")
            .and_then(|sp| sp.child("a:xfrm"))
            .ok_or_else(|| format!("<{}> missing p:grpSpPr/a:xfrm", self.name))?;
        let off = xfrm
            .child("a:off")
            .ok_or_else(|| "p:grpSpPr/a:xfrm missing a:off".to_owned())?;
        let ext = xfrm
            .child("a:ext")
            .ok_or_else(|| "p:grpSpPr/a:xfrm missing a:ext".to_owned())?;
        let ch_off = xfrm
            .child("a:chOff")
            .ok_or_else(|| "p:grpSpPr/a:xfrm missing a:chOff".to_owned())?;
        let ch_ext = xfrm
            .child("a:chExt")
            .ok_or_else(|| "p:grpSpPr/a:xfrm missing a:chExt".to_owned())?;
        Ok(GroupXfrm {
            x: parse_i64_attr(off, "x", "p:grpSpPr/a:xfrm/a:off")?,
            y: parse_i64_attr(off, "y", "p:grpSpPr/a:xfrm/a:off")?,
            cx: parse_i64_attr(ext, "cx", "p:grpSpPr/a:xfrm/a:ext")?,
            cy: parse_i64_attr(ext, "cy", "p:grpSpPr/a:xfrm/a:ext")?,
            ch_x: parse_i64_attr(ch_off, "x", "p:grpSpPr/a:xfrm/a:chOff")?,
            ch_y: parse_i64_attr(ch_off, "y", "p:grpSpPr/a:xfrm/a:chOff")?,
            ch_cx: parse_i64_attr(ch_ext, "cx", "p:grpSpPr/a:xfrm/a:chExt")?,
            ch_cy: parse_i64_attr(ch_ext, "cy", "p:grpSpPr/a:xfrm/a:chExt")?,
        })
    }

    pub fn group_children(&self) -> Vec<&XmlElement> {
        self.child_elements()
            .into_iter()
            .filter(|el| {
                el.name != "p:nvGrpSpPr" && el.name != "p:grpSpPr" && el.name != "p:extLst"
            })
            .collect()
    }

    fn collect_text(&self, out: &mut String) {
        for node in &self.children {
            match node {
                XmlNode::Text(t) => out.push_str(t),
                XmlNode::Element(el) => el.collect_text(out),
            }
        }
    }
}

/// Parsed and structurally validated PPTX archive.
#[derive(Debug)]
pub struct ParsedPptx {
    entries: IndexMap<String, ZipEntry>,
    xml_parts: IndexMap<String, XmlElement>,
}

impl ParsedPptx {
    /// Parses a `.pptx` ZIP buffer via its central directory, parses every XML/rels part, and runs
    /// full OPC, relationship-closure, ID-floor, numeric-bound, and XSD-sequence validation.
    pub fn parse_and_validate(bytes: &[u8]) -> Result<Self, String> {
        let entry_list = parse_zip_central_directory(bytes)?;
        let mut entries = IndexMap::with_capacity(entry_list.len());
        for entry in entry_list {
            if entries.contains_key(&entry.name) {
                return Err(format!("duplicate ZIP entry `{}`", entry.name));
            }
            entries.insert(entry.name.clone(), entry);
        }

        let mut xml_parts = IndexMap::new();
        for (name, entry) in &entries {
            if name.ends_with(".xml") || name.ends_with(".rels") {
                let text = std::str::from_utf8(&entry.data)
                    .map_err(|err| format!("part `{name}` is not valid UTF-8: {err}"))?;
                let root = parse_xml_1_0(text)
                    .map_err(|err| format!("part `{name}` XML 1.0 parse error: {err}"))?;
                xml_parts.insert(name.clone(), root);
            }
        }

        let pkg = Self { entries, xml_parts };
        pkg.validate_structure()?;
        Ok(pkg)
    }

    pub fn entries_map(&self) -> &IndexMap<String, ZipEntry> {
        &self.entries
    }

    pub fn xml(&self, part: &str) -> Result<&XmlElement, String> {
        self.xml_parts
            .get(part)
            .ok_or_else(|| format!("missing XML part `{part}`"))
    }

    pub fn slide(&self, one_based: usize) -> Result<&XmlElement, String> {
        self.xml(&format!("ppt/slides/slide{one_based}.xml"))
    }

    pub fn slide_shapes(&self, one_based: usize) -> Result<Vec<&XmlElement>, String> {
        let sld = self.slide(one_based)?;
        let sp_tree = sld
            .child("p:cSld")
            .and_then(|c| c.child("p:spTree"))
            .ok_or_else(|| format!("slide {one_based} missing p:cSld/p:spTree"))?;
        Ok(sp_tree
            .child_elements()
            .into_iter()
            .filter(|el| el.name != "p:nvGrpSpPr" && el.name != "p:grpSpPr")
            .collect())
    }

    pub fn slide_groups(&self, one_based: usize) -> Result<Vec<&XmlElement>, String> {
        Ok(self
            .slide_shapes(one_based)?
            .into_iter()
            .filter(|el| el.name == "p:grpSp")
            .collect())
    }

    fn validate_structure(&self) -> Result<(), String> {
        // 1. Validate ZIP entry metadata invariants.
        for entry in self.entries.values() {
            if entry.dos_time != FIXED_DOS_TIME || entry.dos_date != FIXED_DOS_DATE {
                return Err(format!(
                    "entry `{}` has non-deterministic DOS timestamp ({:#06x}, {:#06x})",
                    entry.name, entry.dos_time, entry.dos_date
                ));
            }
            if entry.external_attr != FIXED_UNIX_EXTERNAL_ATTR {
                return Err(format!(
                    "entry `{}` has unexpected Unix external_attr {:#010x}",
                    entry.name, entry.external_attr
                ));
            }
            if entry.flags & ZIP_FLAG_DATA_DESCRIPTOR != 0 {
                return Err(format!(
                    "entry `{}` sets forbidden bit-3 data descriptor flag",
                    entry.name
                ));
            }
            let expected_utf8 = !entry.name.is_ascii();
            let actual_utf8 = (entry.flags & ZIP_FLAG_UTF8) != 0;
            if expected_utf8 != actual_utf8 {
                return Err(format!(
                    "entry `{}` UTF-8 flag mismatch (expected {expected_utf8}, got {actual_utf8})",
                    entry.name
                ));
            }
        }

        // 2. Validate `[Content_Types].xml`, media defaults, compression policy, and archive order.
        let ct = self.xml("[Content_Types].xml")?;
        if ct.name != "Types" {
            return Err(format!("expected `<Types>` root, got `<{}>`", ct.name));
        }
        let mut default_exts = IndexSet::new();
        let mut default_ext_order: Vec<String> = Vec::new();
        let mut override_parts = IndexSet::new();
        for child in ct.child_elements() {
            match child.name.as_str() {
                "Default" => {
                    let ext = child
                        .attr("Extension")
                        .ok_or_else(|| "Default missing Extension".to_owned())?;
                    let ct_val = child
                        .attr("ContentType")
                        .ok_or_else(|| "Default missing ContentType".to_owned())?;
                    let ext_lower = ext.to_ascii_lowercase();
                    match ext_lower.as_str() {
                        "png" if ct_val != "image/png" => {
                            return Err(format!(
                                "Content_Types Default `png` has wrong ContentType `{ct_val}`"
                            ));
                        }
                        "jpg" if ct_val != "image/jpeg" => {
                            return Err(format!(
                                "Content_Types Default `jpg` has wrong ContentType `{ct_val}`"
                            ));
                        }
                        "svg" if ct_val != "image/svg+xml" => {
                            return Err(format!(
                                "Content_Types Default `svg` has wrong ContentType `{ct_val}`"
                            ));
                        }
                        _ => {}
                    }
                    default_exts.insert(ext_lower.clone());
                    default_ext_order.push(ext_lower);
                }
                "Override" => {
                    let part_name = child
                        .attr("PartName")
                        .ok_or_else(|| "Override missing PartName".to_owned())?;
                    let _ = child
                        .attr("ContentType")
                        .ok_or_else(|| "Override missing ContentType".to_owned())?;
                    let trimmed = part_name.strip_prefix('/').ok_or_else(|| {
                        format!("Override PartName `{part_name}` missing leading `/`")
                    })?;
                    if !self.entries.contains_key(trimmed) {
                        return Err(format!(
                            "Content_Types Override `{part_name}` points to missing entry `{trimmed}`"
                        ));
                    }
                    override_parts.insert(trimmed.to_owned());
                }
                other => {
                    return Err(format!(
                        "unexpected element `<{other}>` in [Content_Types].xml"
                    ));
                }
            }
        }
        let allowed_default_order = ["rels", "xml", "png", "jpg", "svg"];
        let mut last_default_rank: Option<usize> = None;
        for ext in &default_ext_order {
            let Some(rank) = allowed_default_order
                .iter()
                .position(|&k| k == ext.as_str())
            else {
                return Err(format!(
                    "unexpected Default Extension `{ext}` in [Content_Types].xml"
                ));
            };
            if let Some(prev) = last_default_rank
                && rank <= prev
            {
                return Err(format!(
                    "[Content_Types].xml Default Extension `{ext}` out of deterministic order after `{}`",
                    allowed_default_order[prev]
                ));
            }
            last_default_rank = Some(rank);
        }

        let layout_rels_idx = self
            .entries
            .get_index_of("ppt/slideLayouts/_rels/slideLayout1.xml.rels")
            .ok_or_else(|| "missing ppt/slideLayouts/_rels/slideLayout1.xml.rels".to_owned())?;
        let slide1_idx = self
            .entries
            .get_index_of("ppt/slides/slide1.xml")
            .ok_or_else(|| "missing ppt/slides/slide1.xml".to_owned())?;
        let mut has_media_png = false;
        let mut has_media_jpg = false;
        let mut has_media_svg = false;
        for (idx, (name, entry)) in self.entries.iter().enumerate() {
            if let Some(file_name) = name.strip_prefix("ppt/media/") {
                if !(layout_rels_idx < idx && idx < slide1_idx) {
                    return Err(format!(
                        "media part `{name}` at archive index {idx} must be placed between slideLayout1.xml.rels ({layout_rels_idx}) and slide1.xml ({slide1_idx})"
                    ));
                }
                if file_name.ends_with(".png") {
                    has_media_png = true;
                    if entry.method != 0 {
                        return Err(format!(
                            "PNG media part `{name}` must use ZIP Store (method 0), got {}",
                            entry.method
                        ));
                    }
                } else if file_name.ends_with(".jpg") {
                    has_media_jpg = true;
                    if entry.method != 0 {
                        return Err(format!(
                            "JPEG media part `{name}` must use ZIP Store (method 0), got {}",
                            entry.method
                        ));
                    }
                } else if file_name.ends_with(".svg") {
                    has_media_svg = true;
                    if entry.method != 8 {
                        return Err(format!(
                            "SVG media part `{name}` must use ZIP Deflate (method 8), got {}",
                            entry.method
                        ));
                    }
                } else {
                    return Err(format!("unexpected media part extension `{name}`"));
                }
            }
        }
        if default_exts.contains("png") != has_media_png {
            return Err(format!(
                "[Content_Types].xml `png` Default presence ({}) does not match media parts ({has_media_png})",
                default_exts.contains("png")
            ));
        }
        if default_exts.contains("jpg") != has_media_jpg {
            return Err(format!(
                "[Content_Types].xml `jpg` Default presence ({}) does not match media parts ({has_media_jpg})",
                default_exts.contains("jpg")
            ));
        }
        if default_exts.contains("svg") != has_media_svg {
            return Err(format!(
                "[Content_Types].xml `svg` Default presence ({}) does not match media parts ({has_media_svg})",
                default_exts.contains("svg")
            ));
        }
        for name in self.entries.keys() {
            if name == "[Content_Types].xml" {
                continue;
            }
            if override_parts.contains(name) {
                continue;
            }
            let ext = name
                .rsplit('.')
                .next()
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            if !default_exts.contains(&ext) {
                return Err(format!(
                    "archive part `{name}` has neither Override nor Default content type"
                ));
            }
        }

        // 3. Validate all `.rels` parts & internal target closure.
        let mut rel_maps: IndexMap<String, IndexMap<String, (String, String, bool)>> =
            IndexMap::new();
        for (name, root) in &self.xml_parts {
            if !name.ends_with(".rels") {
                continue;
            }
            if root.name != "Relationships" {
                return Err(format!("expected `<Relationships>` in `{name}`"));
            }
            let base_dir = rels_source_dir(name)?;
            let mut ids = IndexMap::new();
            for rel in root.children_named("Relationship") {
                let id = rel
                    .attr("Id")
                    .ok_or_else(|| format!("`{name}` Relationship missing Id"))?;
                let rel_type = rel
                    .attr("Type")
                    .ok_or_else(|| format!("`{name}` Relationship `{id}` missing Type"))?;
                let target = rel
                    .attr("Target")
                    .ok_or_else(|| format!("`{name}` Relationship `{id}` missing Target"))?;
                let external = rel.attr("TargetMode") == Some("External");
                if ids.contains_key(id) {
                    return Err(format!("duplicate relationship Id `{id}` in `{name}`"));
                }
                if !external {
                    let resolved = resolve_opc_target(&base_dir, target)?;
                    if !self.entries.contains_key(&resolved) {
                        return Err(format!(
                            "`{name}` rel `{id}` target `{target}` resolved to missing part `{resolved}`"
                        ));
                    }
                }
                ids.insert(
                    id.to_owned(),
                    (rel_type.to_owned(), target.to_owned(), external),
                );
            }
            rel_maps.insert(name.clone(), ids);
        }

        // 4. Validate `docProps/app.xml` XSD order (`Slides` before `Application`).
        let app = self.xml("docProps/app.xml")?;
        check_xsd_order(app, &["Slides", "Application"], "docProps/app.xml")?;

        // 5. Validate `ppt/presentation.xml` XSD sequence, IDs, slide dimensions, and rel refs.
        let pres = self.xml("ppt/presentation.xml")?;
        check_xsd_order(
            pres,
            &[
                "p:sldMasterIdLst",
                "p:notesMasterIdLst",
                "p:handoutMasterIdLst",
                "p:sldIdLst",
                "p:sldSz",
                "p:notesSz",
                "p:smartTags",
                "p:embeddedFontLst",
                "p:custShowLst",
                "p:photoAlbum",
                "p:custDataLst",
                "p:kinsoku",
                "p:defaultTextStyle",
                "p:modifyVerifier",
                "p:extLst",
            ],
            "ppt/presentation.xml",
        )?;
        let pres_rels = rel_maps
            .get("ppt/_rels/presentation.xml.rels")
            .ok_or_else(|| "missing ppt/_rels/presentation.xml.rels".to_owned())?;
        check_part_rel_refs(pres, pres_rels, "ppt/presentation.xml")?;

        let sld_sz = pres
            .child("p:sldSz")
            .ok_or_else(|| "presentation.xml missing p:sldSz".to_owned())?;
        if sld_sz.attr("type").is_some() {
            return Err("p:sldSz must not emit `type` attribute".to_owned());
        }
        let cx = parse_i64_attr(sld_sz, "cx", "p:sldSz")?;
        let cy = parse_i64_attr(sld_sz, "cy", "p:sldSz")?;
        if !(914_400..=51_206_400).contains(&cx) || !(914_400..=51_206_400).contains(&cy) {
            return Err(format!("p:sldSz ({cx}, {cy}) out of OOXML bounds"));
        }

        for master_id_el in pres.descendants_named("p:sldMasterId") {
            let id = parse_u64_attr(master_id_el, "id", "p:sldMasterId")?;
            if id < 2_147_483_648 {
                return Err(format!("p:sldMasterId id={id} below floor 2147483648"));
            }
        }
        let mut seen_sld_ids = IndexSet::new();
        let sld_id_els = pres.descendants_named("p:sldId");
        for sld_id_el in &sld_id_els {
            let id = parse_u64_attr(sld_id_el, "id", "p:sldId")?;
            if !(256..2_147_483_648).contains(&id) {
                return Err(format!("p:sldId id={id} outside 256..2147483648"));
            }
            if !seen_sld_ids.insert(id) {
                return Err(format!("duplicate p:sldId id={id}"));
            }
        }

        // 6. Validate `ppt/theme/theme1.xml`.
        let theme = self.xml("ppt/theme/theme1.xml")?;
        let theme_elems = theme
            .child("a:themeElements")
            .ok_or_else(|| "theme1.xml missing a:themeElements".to_owned())?;
        check_xsd_order(
            theme_elems,
            &["a:clrScheme", "a:fontScheme", "a:fmtScheme"],
            "theme1.xml a:themeElements",
        )?;
        let fmt_scheme = theme_elems
            .child("a:fmtScheme")
            .ok_or_else(|| "theme1.xml missing a:fmtScheme".to_owned())?;
        check_xsd_order(
            fmt_scheme,
            &[
                "a:fillStyleLst",
                "a:lnStyleLst",
                "a:effectStyleLst",
                "a:bgFillStyleLst",
            ],
            "theme1.xml a:fmtScheme",
        )?;
        for list_name in [
            "a:fillStyleLst",
            "a:lnStyleLst",
            "a:effectStyleLst",
            "a:bgFillStyleLst",
        ] {
            let list = fmt_scheme
                .child(list_name)
                .ok_or_else(|| format!("a:fmtScheme missing {list_name}"))?;
            if list.child_elements().len() < 3 {
                return Err(format!("a:fmtScheme/{list_name} has fewer than 3 entries"));
            }
        }

        // 7. Validate slideMaster1.xml & slideLayout1.xml.
        let master = self.xml("ppt/slideMasters/slideMaster1.xml")?;
        check_xsd_order(
            master,
            &[
                "p:cSld",
                "p:clrMap",
                "p:sldLayoutIdLst",
                "p:transition",
                "p:timing",
                "p:hf",
                "p:txStyles",
                "p:extLst",
            ],
            "slideMaster1.xml",
        )?;
        for layout_id_el in master.descendants_named("p:sldLayoutId") {
            let id = parse_u64_attr(layout_id_el, "id", "p:sldLayoutId")?;
            if id < 2_147_483_648 {
                return Err(format!("p:sldLayoutId id={id} below floor 2147483648"));
            }
        }
        let master_rels = rel_maps
            .get("ppt/slideMasters/_rels/slideMaster1.xml.rels")
            .ok_or_else(|| "missing slideMaster1.xml.rels".to_owned())?;
        check_part_rel_refs(master, master_rels, "slideMaster1.xml")?;

        let layout = self.xml("ppt/slideLayouts/slideLayout1.xml")?;
        let layout_rels = rel_maps
            .get("ppt/slideLayouts/_rels/slideLayout1.xml.rels")
            .ok_or_else(|| "missing slideLayout1.xml.rels".to_owned())?;
        check_part_rel_refs(layout, layout_rels, "slideLayout1.xml")?;

        // 8. Validate every slide: mandatory rels, rId1=slideLayout1, cNvPr IDs, numeric bounds, XSD order.
        for idx in 1..=sld_id_els.len() {
            let slide_part = format!("ppt/slides/slide{idx}.xml");
            let rels_part = format!("ppt/slides/_rels/slide{idx}.xml.rels");
            let sld = self.xml(&slide_part)?;
            let rels = rel_maps
                .get(&rels_part)
                .ok_or_else(|| format!("missing mandatory slide rels `{rels_part}`"))?;
            let Some((rel_type, target, external)) = rels.get("rId1") else {
                return Err(format!("`{rels_part}` missing rId1"));
            };
            if rel_type
                != "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout"
                || target != "../slideLayouts/slideLayout1.xml"
                || *external
            {
                return Err(format!(
                    "`{rels_part}` rId1 must point to ../slideLayouts/slideLayout1.xml"
                ));
            }
            check_part_rel_refs(sld, rels, &slide_part)?;
            validate_slide_tree(sld, rels, &slide_part)?;
        }

        Ok(())
    }
}

fn validate_slide_tree(
    sld: &XmlElement,
    rels: &IndexMap<String, (String, String, bool)>,
    part: &str,
) -> Result<(), String> {
    let sp_tree = sld
        .child("p:cSld")
        .and_then(|c| c.child("p:spTree"))
        .ok_or_else(|| format!("{part} missing p:cSld/p:spTree"))?;

    let mut seen_ids = IndexSet::new();
    let mut prev_shape_id: u64 = 1;
    for (idx, cnv) in sp_tree.descendants_named("p:cNvPr").into_iter().enumerate() {
        let id = parse_u64_attr(cnv, "id", part)?;
        if !seen_ids.insert(id) {
            return Err(format!("{part} duplicate p:cNvPr id={id}"));
        }
        if idx == 0 {
            if id != 1 {
                return Err(format!("{part} root spTree cNvPr id must be 1, got {id}"));
            }
        } else {
            if id < 2 || id <= prev_shape_id {
                return Err(format!(
                    "{part} non-monotonic shape cNvPr id={id} after {prev_shape_id}"
                ));
            }
            prev_shape_id = id;
        }
    }

    for sp_pr in sld.descendants_named("p:spPr") {
        check_xsd_order(
            sp_pr,
            &[
                "a:xfrm",
                "a:custGeom",
                "a:prstGeom",
                "a:noFill",
                "a:solidFill",
                "a:gradFill",
                "a:blipFill",
                "a:ln",
                "a:effectLst",
                "a:scene3d",
                "a:sp3d",
                "a:extLst",
            ],
            part,
        )?;
    }

    for ppr in sld.descendants_named("a:pPr") {
        check_xsd_order(
            ppr,
            &[
                "a:lnSpc",
                "a:spcBef",
                "a:spcAft",
                "a:buClrTx",
                "a:buClr",
                "a:buSzTx",
                "a:buSzPct",
                "a:buSzPts",
                "a:buFontTx",
                "a:buFont",
                "a:buNone",
                "a:buAutoNum",
                "a:buChar",
                "a:buBlip",
                "a:tabLst",
                "a:defRPr",
                "a:extLst",
            ],
            part,
        )?;
        if ppr.attr("lvl").is_some() {
            let lvl = parse_i64_attr(ppr, "lvl", part)?;
            if !(0..=8).contains(&lvl) {
                return Err(format!("{part} a:pPr lvl={lvl} out of 0..=8"));
            }
        }
        if ppr.attr("marL").is_some() {
            let mar_l = parse_i64_attr(ppr, "marL", part)?;
            if !(0..=51_206_400).contains(&mar_l) {
                return Err(format!("{part} a:pPr marL={mar_l} out of bounds"));
            }
        }
        if ppr.attr("indent").is_some() {
            let indent = parse_i64_attr(ppr, "indent", part)?;
            if !(-51_206_400..=51_206_400).contains(&indent) {
                return Err(format!("{part} a:pPr indent={indent} out of bounds"));
            }
        }
    }

    for rpr_tag in ["a:rPr", "a:endParaRPr"] {
        for rpr in sld.descendants_named(rpr_tag) {
            check_xsd_order(
                rpr,
                &[
                    "a:ln",
                    "a:noFill",
                    "a:solidFill",
                    "a:gradFill",
                    "a:effectLst",
                    "a:highlight",
                    "a:uLnTx",
                    "a:uLn",
                    "a:uFillTx",
                    "a:uFill",
                    "a:latin",
                    "a:ea",
                    "a:cs",
                    "a:sym",
                    "a:hlinkClick",
                    "a:hlinkMouseOver",
                    "a:rtl",
                    "a:extLst",
                ],
                part,
            )?;
            if rpr.attr("sz").is_some() {
                let sz = parse_i64_attr(rpr, "sz", part)?;
                if !(100..=400_000).contains(&sz) {
                    return Err(format!("{part} {rpr_tag} sz={sz} out of 100..=400000"));
                }
            }
        }
    }

    for at in sld.descendants_named("a:t") {
        if at.attr("xml:space").is_some() {
            return Err(format!(
                "{part} `<a:t>` must not emit invalid `xml:space` attribute"
            ));
        }
    }
    for lin in sld.descendants_named("a:lin") {
        let ang = parse_i64_attr(lin, "ang", part)?;
        if !(0..21_600_000).contains(&ang) {
            return Err(format!("{part} a:lin ang={ang} outside 0..21600000"));
        }
    }
    for gs in sld.descendants_named("a:gs") {
        let pos = parse_i64_attr(gs, "pos", part)?;
        if !(0..=100_000).contains(&pos) {
            return Err(format!("{part} a:gs pos={pos} outside 0..=100000"));
        }
    }
    for alpha in sld.descendants_named("a:alpha") {
        let val = parse_i64_attr(alpha, "val", part)?;
        if !(0..=100_000).contains(&val) {
            return Err(format!("{part} a:alpha val={val} outside 0..=100000"));
        }
    }
    for ln_tag in ["a:ln", "a:lnL", "a:lnR", "a:lnT", "a:lnB"] {
        for ln in sld.descendants_named(ln_tag) {
            check_xsd_order(
                ln,
                &[
                    "a:noFill",
                    "a:solidFill",
                    "a:gradFill",
                    "a:pattFill",
                    "a:prstDash",
                    "a:custDash",
                    "a:round",
                    "a:bevel",
                    "a:miter",
                    "a:headEnd",
                    "a:tailEnd",
                    "a:extLst",
                ],
                part,
            )?;
            if ln.attr("w").is_some() {
                let w = parse_i64_attr(ln, "w", part)?;
                if !(0..=MAX_LINE_WIDTH_EMU).contains(&w) {
                    return Err(format!(
                        "{part} {ln_tag} w={w} outside 0..={MAX_LINE_WIDTH_EMU}"
                    ));
                }
            }
        }
    }
    for spc in sld.descendants_named("a:spcPts") {
        let val = parse_i64_attr(spc, "val", part)?;
        if !(0..=158_400).contains(&val) {
            return Err(format!("{part} a:spcPts val={val} outside 0..=158400"));
        }
    }
    for bu_sz in sld.descendants_named("a:buSzPts") {
        let val = parse_i64_attr(bu_sz, "val", part)?;
        if !(100..=400_000).contains(&val) {
            return Err(format!("{part} a:buSzPts val={val} outside 100..=400000"));
        }
    }
    for auto in sld.descendants_named("a:buAutoNum") {
        if auto.attr("startAt").is_some() {
            let val = parse_i64_attr(auto, "startAt", part)?;
            if !(1..=32_767).contains(&val) {
                return Err(format!(
                    "{part} a:buAutoNum startAt={val} outside 1..=32767"
                ));
            }
        }
    }
    validate_slide_graphic_frames_and_tables(sld, part)?;
    validate_slide_pictures(sld, rels, part)?;
    validate_slide_groups(sld, part)?;
    validate_slide_custom_geoms(sld, part)?;
    validate_slide_connectors_and_xfrms(sld, part)?;
    Ok(())
}

fn validate_slide_groups(sld: &XmlElement, part: &str) -> Result<(), String> {
    for grp in sld.descendants_named("p:grpSp") {
        let children = grp.child_elements();
        if children.len() < 2
            || children[0].name != "p:nvGrpSpPr"
            || children[1].name != "p:grpSpPr"
        {
            return Err(format!(
                "{part} p:grpSp must begin with p:nvGrpSpPr followed by p:grpSpPr"
            ));
        }
        let mut saw_ext_lst = false;
        for child in &children[2..] {
            if saw_ext_lst {
                return Err(format!(
                    "{part} p:grpSp child `<{}>` appeared after p:extLst",
                    child.name
                ));
            }
            match child.name.as_str() {
                "p:sp" | "p:grpSp" | "p:graphicFrame" | "p:cxnSp" | "p:pic" | "p:contentPart" => {}
                "p:extLst" => saw_ext_lst = true,
                other => {
                    return Err(format!(
                        "{part} unexpected child `<{other}>` inside p:grpSp"
                    ));
                }
            }
        }

        let nv = children[0];
        check_xsd_order(nv, &["p:cNvPr", "p:cNvGrpSpPr", "p:nvPr"], part)?;
        for req in ["p:cNvPr", "p:cNvGrpSpPr", "p:nvPr"] {
            if nv.children_named(req).len() != 1 {
                return Err(format!(
                    "{part} p:nvGrpSpPr must contain exactly one `{req}`"
                ));
            }
        }

        let grp_sp_pr = children[1];
        check_xsd_order(
            grp_sp_pr,
            &[
                "a:xfrm",
                "a:noFill",
                "a:solidFill",
                "a:gradFill",
                "a:blipFill",
                "a:pattFill",
                "a:grpFill",
                "a:effectLst",
                "a:effectDag",
                "a:scene3d",
                "a:extLst",
            ],
            part,
        )?;
        let xfrm = grp_sp_pr
            .child("a:xfrm")
            .ok_or_else(|| format!("{part} p:grpSp/p:grpSpPr missing a:xfrm"))?;
        check_xsd_order(xfrm, &["a:off", "a:ext", "a:chOff", "a:chExt"], part)?;
        for req in ["a:off", "a:ext", "a:chOff", "a:chExt"] {
            if xfrm.children_named(req).len() != 1 {
                return Err(format!(
                    "{part} p:grpSp/p:grpSpPr/a:xfrm must contain exactly one `{req}`"
                ));
            }
        }
        let g = grp.grp_sp_xfrm()?;
        for (label, val) in [
            ("a:off x", g.x),
            ("a:off y", g.y),
            ("a:chOff x", g.ch_x),
            ("a:chOff y", g.ch_y),
        ] {
            if !(-MAX_COORD_EMU..=MAX_COORD_EMU).contains(&val) {
                return Err(format!(
                    "{part} p:grpSp {label}={val} outside OOXML coordinate bounds"
                ));
            }
        }
        for (label, val) in [
            ("a:ext cx", g.cx),
            ("a:ext cy", g.cy),
            ("a:chExt cx", g.ch_cx),
            ("a:chExt cy", g.ch_cy),
        ] {
            if !(1..=MAX_COORD_EMU).contains(&val) {
                return Err(format!(
                    "{part} p:grpSp {label}={val} must be in 1..={MAX_COORD_EMU}"
                ));
            }
        }
    }
    Ok(())
}

fn validate_slide_custom_geoms(sld: &XmlElement, part: &str) -> Result<(), String> {
    for cust in sld.descendants_named("a:custGeom") {
        check_xsd_order(
            cust,
            &[
                "a:avLst",
                "a:gdLst",
                "a:ahLst",
                "a:cxnLst",
                "a:rect",
                "a:pathLst",
            ],
            part,
        )?;
        let path_lists = cust.children_named("a:pathLst");
        if path_lists.len() != 1 {
            return Err(format!(
                "{part} a:custGeom must contain exactly one a:pathLst, got {}",
                path_lists.len()
            ));
        }
        if let Some(rect) = cust.child("a:rect") {
            for attr in ["l", "t", "r", "b"] {
                if rect.attr(attr).is_none() {
                    return Err(format!("{part} a:custGeom/a:rect missing `{attr}`"));
                }
            }
        }
        let path_lst = path_lists[0];
        check_xsd_order(path_lst, &["a:path"], part)?;
        let paths = path_lst.children_named("a:path");
        if paths.is_empty() {
            return Err(format!(
                "{part} a:custGeom/a:pathLst must contain at least one a:path"
            ));
        }
        for path in paths {
            let w = parse_i64_attr(path, "w", part)?;
            let h = parse_i64_attr(path, "h", part)?;
            if !(1..=MAX_COORD_EMU).contains(&w) || !(1..=MAX_COORD_EMU).contains(&h) {
                return Err(format!(
                    "{part} a:path dimensions (w={w}, h={h}) must be in 1..={MAX_COORD_EMU}"
                ));
            }
            if let Some(fill_mode) = path.attr("fill")
                && !matches!(
                    fill_mode,
                    "none" | "norm" | "lighten" | "lightenLess" | "darken" | "darkenLess"
                )
            {
                return Err(format!("{part} a:path invalid fill=\"{fill_mode}\""));
            }
            for cmd in path.child_elements() {
                let expected_pts = match cmd.name.as_str() {
                    "a:moveTo" | "a:lnTo" => 1,
                    "a:quadBezTo" => 2,
                    "a:cubicBezTo" => 3,
                    "a:close" | "a:arcTo" => 0,
                    other => {
                        return Err(format!(
                            "{part} unexpected command `<{other}>` inside a:path"
                        ));
                    }
                };
                let cmd_children = cmd.child_elements();
                if cmd_children.len() != expected_pts {
                    return Err(format!(
                        "{part} `<{}>` expected {expected_pts} a:pt child(ren), got {}",
                        cmd.name,
                        cmd_children.len()
                    ));
                }
                for pt_el in cmd_children {
                    if pt_el.name != "a:pt" {
                        return Err(format!(
                            "{part} `<{}>` expected `<a:pt>`, got `<{}>`",
                            cmd.name, pt_el.name
                        ));
                    }
                    let px = parse_i64_attr(pt_el, "x", part)?;
                    let py = parse_i64_attr(pt_el, "y", part)?;
                    if !(0..=w).contains(&px) || !(0..=h).contains(&py) {
                        return Err(format!(
                            "{part} `<{}>` a:pt ({px}, {py}) outside path bounds 0..={w}, 0..={h}",
                            cmd.name
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn validate_slide_connectors_and_xfrms(sld: &XmlElement, part: &str) -> Result<(), String> {
    for cxn in sld.descendants_named("p:cxnSp") {
        check_xsd_order(cxn, &["p:nvCxnSpPr", "p:spPr", "p:style", "p:extLst"], part)?;
        for req in ["p:nvCxnSpPr", "p:spPr"] {
            if cxn.children_named(req).len() != 1 {
                return Err(format!("{part} p:cxnSp must contain exactly one `{req}`"));
            }
        }
        let nv = cxn
            .child("p:nvCxnSpPr")
            .ok_or_else(|| format!("{part} p:cxnSp missing p:nvCxnSpPr"))?;
        check_xsd_order(nv, &["p:cNvPr", "p:cNvCxnSpPr", "p:nvPr"], part)?;
        for req in ["p:cNvPr", "p:cNvCxnSpPr", "p:nvPr"] {
            if nv.children_named(req).len() != 1 {
                return Err(format!(
                    "{part} p:nvCxnSpPr must contain exactly one `{req}`"
                ));
            }
        }
        let (x, y, cx, cy) = cxn.sp_pr_xfrm()?;
        if !(-MAX_COORD_EMU..=MAX_COORD_EMU).contains(&x)
            || !(-MAX_COORD_EMU..=MAX_COORD_EMU).contains(&y)
        {
            return Err(format!(
                "{part} p:cxnSp xfrm offset ({x}, {y}) out of bounds"
            ));
        }
        if !(0..=MAX_COORD_EMU).contains(&cx) || !(0..=MAX_COORD_EMU).contains(&cy) {
            return Err(format!(
                "{part} p:cxnSp xfrm extent ({cx}, {cy}) out of bounds"
            ));
        }
    }

    for xfrm in sld.descendants_named("a:xfrm") {
        for flip_attr in ["flipH", "flipV"] {
            let _ = parse_bool_attr(xfrm.attr(flip_attr), flip_attr)
                .map_err(|err| format!("{part} a:xfrm {err}"))?;
        }
    }

    for tx_body in sld.descendants_named("p:txBody") {
        check_xsd_order(tx_body, &["a:bodyPr", "a:lstStyle", "a:p"], part)?;
        if tx_body.children_named("a:bodyPr").len() != 1 {
            return Err(format!("{part} p:txBody must contain exactly one a:bodyPr"));
        }
        if tx_body.children_named("a:lstStyle").len() > 1 {
            return Err(format!("{part} p:txBody has multiple a:lstStyle elements"));
        }
        if tx_body.children_named("a:p").is_empty() {
            return Err(format!(
                "{part} p:txBody must contain at least one a:p element"
            ));
        }
    }

    Ok(())
}

fn validate_slide_pictures(
    sld: &XmlElement,
    rels: &IndexMap<String, (String, String, bool)>,
    part: &str,
) -> Result<(), String> {
    const IMAGE_REL_TYPE: &str =
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
    const SVG_BLIP_URI: &str = "{96DAC541-7B7A-43D3-8B79-37D633B846F1}";
    const XMLNS_ASVG: &str = "http://schemas.microsoft.com/office/drawing/2016/SVG/main";

    for pic in sld.descendants_named("p:pic") {
        check_xsd_order(
            pic,
            &["p:nvPicPr", "p:blipFill", "p:spPr", "p:style", "p:extLst"],
            part,
        )?;
        for req in ["p:nvPicPr", "p:blipFill", "p:spPr"] {
            if pic.children_named(req).len() != 1 {
                return Err(format!("{part} p:pic must contain exactly one `{req}`"));
            }
        }

        let nv = pic
            .child("p:nvPicPr")
            .ok_or_else(|| format!("{part} p:pic missing p:nvPicPr"))?;
        check_xsd_order(nv, &["p:cNvPr", "p:cNvPicPr", "p:nvPr"], part)?;
        for req in ["p:cNvPr", "p:cNvPicPr", "p:nvPr"] {
            if nv.children_named(req).len() != 1 {
                return Err(format!("{part} p:nvPicPr must contain exactly one `{req}`"));
            }
        }
        let cnv_pic_pr = nv
            .child("p:cNvPicPr")
            .ok_or_else(|| format!("{part} p:nvPicPr missing p:cNvPicPr"))?;
        check_xsd_order(cnv_pic_pr, &["a:picLocks", "a:extLst"], part)?;

        let blip_fill = pic
            .child("p:blipFill")
            .ok_or_else(|| format!("{part} p:pic missing p:blipFill"))?;
        check_xsd_order(
            blip_fill,
            &["a:blip", "a:srcRect", "a:tile", "a:stretch"],
            part,
        )?;
        if blip_fill.children_named("a:blip").len() != 1 {
            return Err(format!("{part} p:blipFill must contain exactly one a:blip"));
        }
        if blip_fill.children_named("a:srcRect").len() > 1 {
            return Err(format!("{part} p:blipFill has multiple a:srcRect elements"));
        }
        if blip_fill.children_named("a:stretch").len() != 1 {
            return Err(format!(
                "{part} p:blipFill must contain exactly one a:stretch"
            ));
        }

        let blip = blip_fill
            .child("a:blip")
            .ok_or_else(|| format!("{part} p:blipFill missing a:blip"))?;
        let embed_rid = blip
            .attr("r:embed")
            .ok_or_else(|| format!("{part} a:blip missing r:embed"))?;
        let Some((rel_type, _target, external)) = rels.get(embed_rid) else {
            return Err(format!(
                "{part} a:blip references unknown rId `{embed_rid}`"
            ));
        };
        if rel_type != IMAGE_REL_TYPE || *external {
            return Err(format!(
                "{part} a:blip r:embed=`{embed_rid}` must reference an internal image relationship"
            ));
        }

        // Strict ECMA-376 CT_Blip XSD child order (`a:alphaModFix` strictly before `a:extLst`).
        check_xsd_order(
            blip,
            &[
                "a:alphaBiLevel",
                "a:alphaCeiling",
                "a:alphaFloor",
                "a:alphaInv",
                "a:alphaMod",
                "a:alphaModFix",
                "a:alphaRepl",
                "a:biLevel",
                "a:blur",
                "a:clrChange",
                "a:clrRepl",
                "a:duotone",
                "a:fillOverlay",
                "a:grayscl",
                "a:hsl",
                "a:lum",
                "a:tint",
                "a:extLst",
            ],
            part,
        )?;
        if let Some(alpha_mod) = blip.child("a:alphaModFix") {
            let amt = parse_i64_attr(alpha_mod, "amt", part)?;
            if !(0..=100_000).contains(&amt) {
                return Err(format!("{part} a:alphaModFix amt={amt} outside 0..=100000"));
            }
        }
        if let Some(ext_lst) = blip.child("a:extLst") {
            check_xsd_order(ext_lst, &["a:ext"], part)?;
            for ext in ext_lst.children_named("a:ext") {
                if let Some(svg_blip) = ext.child("asvg:svgBlip") {
                    if ext.attr("uri") != Some(SVG_BLIP_URI) {
                        return Err(format!(
                            "{part} asvg:svgBlip a:ext has unexpected uri `{:?}`",
                            ext.attr("uri")
                        ));
                    }
                    if svg_blip.attr("xmlns:asvg") != Some(XMLNS_ASVG) {
                        return Err(format!(
                            "{part} asvg:svgBlip missing or invalid xmlns:asvg `{:?}`",
                            svg_blip.attr("xmlns:asvg")
                        ));
                    }
                    let svg_rid = svg_blip
                        .attr("r:embed")
                        .ok_or_else(|| format!("{part} asvg:svgBlip missing r:embed"))?;
                    let Some((svg_rel_type, svg_target, svg_ext)) = rels.get(svg_rid) else {
                        return Err(format!(
                            "{part} asvg:svgBlip references unknown rId `{svg_rid}`"
                        ));
                    };
                    if svg_rel_type != IMAGE_REL_TYPE || *svg_ext || !svg_target.ends_with(".svg") {
                        return Err(format!(
                            "{part} asvg:svgBlip r:embed=`{svg_rid}` must target an internal .svg image part, got `{svg_target}`"
                        ));
                    }
                }
            }
        }

        if let Some(src_rect) = blip_fill.child("a:srcRect") {
            let mut vals = [0_i64; 4];
            for (idx, attr) in ["l", "t", "r", "b"].into_iter().enumerate() {
                if src_rect.attr(attr).is_some() {
                    let v = parse_i64_attr(src_rect, attr, part)?;
                    if !(0..=100_000).contains(&v) {
                        return Err(format!("{part} a:srcRect {attr}={v} outside 0..=100000"));
                    }
                    vals[idx] = v;
                }
            }
            if vals[0] + vals[2] >= 100_000 {
                return Err(format!(
                    "{part} a:srcRect horizontal crop l+r={} must be < 100000",
                    vals[0] + vals[2]
                ));
            }
            if vals[1] + vals[3] >= 100_000 {
                return Err(format!(
                    "{part} a:srcRect vertical crop t+b={} must be < 100000",
                    vals[1] + vals[3]
                ));
            }
        }

        let stretch = blip_fill
            .child("a:stretch")
            .ok_or_else(|| format!("{part} p:blipFill missing a:stretch"))?;
        check_xsd_order(stretch, &["a:fillRect"], part)?;

        let (x, y, cx, cy) = pic.sp_pr_xfrm()?;
        if !(-MAX_COORD_EMU..=MAX_COORD_EMU).contains(&x)
            || !(-MAX_COORD_EMU..=MAX_COORD_EMU).contains(&y)
        {
            return Err(format!("{part} p:pic xfrm offset ({x}, {y}) out of bounds"));
        }
        if !(0..=MAX_COORD_EMU).contains(&cx) || !(0..=MAX_COORD_EMU).contains(&cy) {
            return Err(format!(
                "{part} p:pic xfrm extent ({cx}, {cy}) out of bounds"
            ));
        }
    }
    Ok(())
}

fn validate_slide_graphic_frames_and_tables(sld: &XmlElement, part: &str) -> Result<(), String> {
    for gf in sld.descendants_named("p:graphicFrame") {
        check_xsd_order(
            gf,
            &["p:nvGraphicFramePr", "p:xfrm", "a:graphic", "p:extLst"],
            part,
        )?;
        let nv = gf
            .child("p:nvGraphicFramePr")
            .ok_or_else(|| format!("{part} p:graphicFrame missing p:nvGraphicFramePr"))?;
        check_xsd_order(nv, &["p:cNvPr", "p:cNvGraphicFramePr", "p:nvPr"], part)?;
        for req in ["p:cNvPr", "p:cNvGraphicFramePr", "p:nvPr"] {
            if nv.children_named(req).len() != 1 {
                return Err(format!(
                    "{part} p:nvGraphicFramePr must contain exactly one `{req}`"
                ));
            }
        }

        let cnv_gf_pr = nv
            .child("p:cNvGraphicFramePr")
            .ok_or_else(|| format!("{part} p:nvGraphicFramePr missing p:cNvGraphicFramePr"))?;
        check_xsd_order(cnv_gf_pr, &["a:graphicFrameLocks", "a:extLst"], part)?;

        let xfrm = gf
            .child("p:xfrm")
            .ok_or_else(|| format!("{part} p:graphicFrame missing p:xfrm"))?;
        check_xsd_order(xfrm, &["a:off", "a:ext"], part)?;
        let off = xfrm
            .child("a:off")
            .ok_or_else(|| format!("{part} p:xfrm missing a:off"))?;
        let ext = xfrm
            .child("a:ext")
            .ok_or_else(|| format!("{part} p:xfrm missing a:ext"))?;
        for attr in ["x", "y"] {
            let val = parse_i64_attr(off, attr, part)?;
            if !(-MAX_COORD_EMU..=MAX_COORD_EMU).contains(&val) {
                return Err(format!("{part} p:xfrm/a:off {attr}={val} out of bounds"));
            }
        }
        for attr in ["cx", "cy"] {
            let val = parse_i64_attr(ext, attr, part)?;
            if !(0..=MAX_COORD_EMU).contains(&val) {
                return Err(format!("{part} p:xfrm/a:ext {attr}={val} out of bounds"));
            }
        }

        let graphic = gf
            .child("a:graphic")
            .ok_or_else(|| format!("{part} p:graphicFrame missing a:graphic"))?;
        check_xsd_order(graphic, &["a:graphicData"], part)?;
        let graphic_data = graphic
            .child("a:graphicData")
            .ok_or_else(|| format!("{part} a:graphic missing a:graphicData"))?;
        let Some(uri) = graphic_data.attr("uri") else {
            return Err(format!("{part} a:graphicData missing `uri` attribute"));
        };
        if uri == "http://schemas.openxmlformats.org/drawingml/2006/table"
            && graphic_data.children_named("a:tbl").len() != 1
        {
            return Err(format!(
                "{part} table a:graphicData must contain exactly one a:tbl"
            ));
        }
    }

    for tbl in sld.descendants_named("a:tbl") {
        check_xsd_order(tbl, &["a:tblPr", "a:tblGrid", "a:tr"], part)?;
        if tbl.children_named("a:tblPr").len() > 1 {
            return Err(format!("{part} a:tbl has multiple a:tblPr elements"));
        }
        let grids = tbl.children_named("a:tblGrid");
        if grids.len() != 1 {
            return Err(format!(
                "{part} a:tbl must contain exactly one a:tblGrid, got {}",
                grids.len()
            ));
        }
        let grid = grids[0];
        check_xsd_order(grid, &["a:gridCol"], part)?;
        let grid_cols = grid.children_named("a:gridCol");
        if grid_cols.is_empty() {
            return Err(format!(
                "{part} a:tblGrid must contain at least one a:gridCol"
            ));
        }
        for col in &grid_cols {
            let w = parse_i64_attr(col, "w", part)?;
            if !(0..=MAX_COORD_EMU).contains(&w) {
                return Err(format!("{part} a:gridCol w={w} out of bounds"));
            }
        }
        let col_count = grid_cols.len();

        for (row_idx, tr) in tbl.children_named("a:tr").into_iter().enumerate() {
            let h = parse_i64_attr(tr, "h", part)?;
            if !(0..=MAX_COORD_EMU).contains(&h) {
                return Err(format!("{part} a:tr[{row_idx}] h={h} out of bounds"));
            }
            check_xsd_order(tr, &["a:tc", "a:extLst"], part)?;
            let cells = tr.children_named("a:tc");
            if cells.len() != col_count {
                return Err(format!(
                    "{part} a:tr[{row_idx}] has {} a:tc cells, expected {col_count} matching a:tblGrid",
                    cells.len()
                ));
            }
            let mut remaining_merge: usize = 0;
            for (col_idx, tc) in cells.iter().enumerate() {
                let grid_span = match tc.attr("gridSpan") {
                    Some(raw) => {
                        let val = raw.parse::<usize>().map_err(|err| {
                            format!(
                                "{part} a:tr[{row_idx}]/a:tc[{col_idx}] invalid gridSpan=\"{raw}\": {err}"
                            )
                        })?;
                        if val < 1 {
                            return Err(format!(
                                "{part} a:tr[{row_idx}]/a:tc[{col_idx}] gridSpan must be >= 1, got {val}"
                            ));
                        }
                        Some(val)
                    }
                    None => None,
                };
                let is_h_merge = match tc.attr("hMerge") {
                    Some("1" | "true") => true,
                    Some("0" | "false") | None => false,
                    Some(other) => {
                        return Err(format!(
                            "{part} a:tr[{row_idx}]/a:tc[{col_idx}] invalid hMerge=\"{other}\""
                        ));
                    }
                };
                if remaining_merge > 0 {
                    if !is_h_merge {
                        return Err(format!(
                            "{part} a:tr[{row_idx}]/a:tc[{col_idx}] missing hMerge=\"1\" inside gridSpan"
                        ));
                    }
                    if grid_span.is_some() {
                        return Err(format!(
                            "{part} a:tr[{row_idx}]/a:tc[{col_idx}] hMerge cell must not specify gridSpan"
                        ));
                    }
                    remaining_merge -= 1;
                } else {
                    if is_h_merge {
                        return Err(format!(
                            "{part} a:tr[{row_idx}]/a:tc[{col_idx}] unexpected hMerge without preceding gridSpan"
                        ));
                    }
                    let span = grid_span.unwrap_or(1);
                    if col_idx + span > col_count {
                        return Err(format!(
                            "{part} a:tr[{row_idx}]/a:tc[{col_idx}] gridSpan={span} exceeds {col_count} columns"
                        ));
                    }
                    remaining_merge = span - 1;
                }
            }
            if remaining_merge != 0 {
                return Err(format!(
                    "{part} a:tr[{row_idx}] unterminated gridSpan ({remaining_merge} trailing hMerge cells missing)"
                ));
            }
        }
    }

    for tc in sld.descendants_named("a:tc") {
        check_xsd_order(tc, &["a:txBody", "a:tcPr", "a:extLst"], part)?;
    }

    for tx_body in sld.descendants_named("a:txBody") {
        check_xsd_order(tx_body, &["a:bodyPr", "a:lstStyle", "a:p"], part)?;
        if tx_body.children_named("a:bodyPr").len() != 1 {
            return Err(format!("{part} a:txBody must contain exactly one a:bodyPr"));
        }
        if tx_body.children_named("a:lstStyle").len() > 1 {
            return Err(format!("{part} a:txBody has multiple a:lstStyle elements"));
        }
        if tx_body.children_named("a:p").is_empty() {
            return Err(format!(
                "{part} a:txBody must contain at least one a:p element"
            ));
        }
    }

    for tc_pr in sld.descendants_named("a:tcPr") {
        check_xsd_order(
            tc_pr,
            &[
                "a:lnL",
                "a:lnR",
                "a:lnT",
                "a:lnB",
                "a:lnTlToBr",
                "a:lnBlToTr",
                "a:cell3D",
                "a:noFill",
                "a:solidFill",
                "a:gradFill",
                "a:blipFill",
                "a:pattFill",
                "a:grpFill",
                "a:headers",
                "a:extLst",
            ],
            part,
        )?;
        for border_tag in ["a:lnL", "a:lnR", "a:lnT", "a:lnB"] {
            if tc_pr.children_named(border_tag).len() > 1 {
                return Err(format!(
                    "{part} a:tcPr contains duplicate `{border_tag}` elements"
                ));
            }
        }
        let fill_count = tc_pr
            .child_elements()
            .into_iter()
            .filter(|el| {
                matches!(
                    el.name.as_str(),
                    "a:noFill"
                        | "a:solidFill"
                        | "a:gradFill"
                        | "a:blipFill"
                        | "a:pattFill"
                        | "a:grpFill"
                )
            })
            .count();
        if fill_count > 1 {
            return Err(format!(
                "{part} a:tcPr contains multiple fill elements ({fill_count})"
            ));
        }
        for margin_attr in ["marL", "marR", "marT", "marB"] {
            if tc_pr.attr(margin_attr).is_some() {
                let val = parse_i64_attr(tc_pr, margin_attr, part)?;
                if !(0..=MAX_COORD32_EMU).contains(&val) {
                    return Err(format!(
                        "{part} a:tcPr {margin_attr}={val} outside ST_Coordinate32 non-negative bounds 0..={MAX_COORD32_EMU}"
                    ));
                }
            }
        }
        if let Some(anchor) = tc_pr.attr("anchor")
            && !matches!(anchor, "t" | "ctr" | "b" | "just" | "dist")
        {
            return Err(format!("{part} a:tcPr invalid anchor=\"{anchor}\""));
        }
    }

    Ok(())
}

fn check_part_rel_refs(
    el: &XmlElement,
    rels: &IndexMap<String, (String, String, bool)>,
    part: &str,
) -> Result<(), String> {
    for attr_name in ["r:id", "r:embed"] {
        if let Some(rid) = el.attr(attr_name)
            && !rels.contains_key(rid)
        {
            return Err(format!(
                "{part} `<{}>` references unknown relationship `{attr_name}=\"{rid}\"`",
                el.name
            ));
        }
    }
    for child in el.child_elements() {
        check_part_rel_refs(child, rels, part)?;
    }
    Ok(())
}

fn check_xsd_order(parent: &XmlElement, allowed_order: &[&str], ctx: &str) -> Result<(), String> {
    let mut last_rank: Option<usize> = None;
    for child in parent.child_elements() {
        let Some(rank) = allowed_order.iter().position(|&tag| tag == child.name) else {
            return Err(format!(
                "{ctx}: unexpected child `<{}>` inside `<{}>`",
                child.name, parent.name
            ));
        };
        if let Some(prev) = last_rank
            && rank < prev
        {
            return Err(format!(
                "{ctx}: XSD child order violation inside `<{}>`: `<{}>` appeared after `<{}>`",
                parent.name, child.name, allowed_order[prev]
            ));
        }
        last_rank = Some(rank);
    }
    Ok(())
}

fn parse_bool_attr(raw: Option<&str>, attr: &str) -> Result<bool, String> {
    match raw {
        None | Some("0" | "false") => Ok(false),
        Some("1" | "true") => Ok(true),
        Some(other) => Err(format!("invalid boolean `{attr}=\"{other}\"`")),
    }
}

fn parse_i64_attr(el: &XmlElement, attr: &str, ctx: &str) -> Result<i64, String> {
    let raw = el
        .attr(attr)
        .ok_or_else(|| format!("{ctx}: `<{}>` missing `{attr}`", el.name))?;
    raw.parse::<i64>().map_err(|err| {
        format!(
            "{ctx}: `<{}>` invalid integer `{attr}=\"{raw}\"`: {err}",
            el.name
        )
    })
}

fn parse_u64_attr(el: &XmlElement, attr: &str, ctx: &str) -> Result<u64, String> {
    let raw = el
        .attr(attr)
        .ok_or_else(|| format!("{ctx}: `<{}>` missing `{attr}`", el.name))?;
    raw.parse::<u64>().map_err(|err| {
        format!(
            "{ctx}: `<{}>` invalid u64 `{attr}=\"{raw}\"`: {err}",
            el.name
        )
    })
}

fn rels_source_dir(rels_path: &str) -> Result<String, String> {
    if rels_path == "_rels/.rels" {
        return Ok(String::new());
    }
    let Some((prefix, _)) = rels_path.split_once("_rels/") else {
        return Err(format!("invalid rels path `{rels_path}`"));
    };
    Ok(prefix.trim_end_matches('/').to_owned())
}

fn resolve_opc_target(base_dir: &str, target: &str) -> Result<String, String> {
    let mut segments: Vec<&str> = if target.starts_with('/') || base_dir.is_empty() {
        Vec::new()
    } else {
        base_dir.split('/').collect()
    };
    for part in target.trim_start_matches('/').split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if segments.pop().is_none() {
                    return Err(format!("OPC target `{target}` escapes archive root"));
                }
            }
            seg => segments.push(seg),
        }
    }
    Ok(segments.join("/"))
}

// ---------------------------------------------------------------------------
// Pure-Rust ZIP central-directory parser
// ---------------------------------------------------------------------------

fn read_le_u16(bytes: &[u8], off: usize) -> Result<u16, String> {
    let slice = bytes
        .get(off..off + 2)
        .ok_or_else(|| format!("ZIP truncated reading u16 at {off}"))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_le_u32(bytes: &[u8], off: usize) -> Result<u32, String> {
    let slice = bytes
        .get(off..off + 4)
        .ok_or_else(|| format!("ZIP truncated reading u32 at {off}"))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn parse_zip_central_directory(bytes: &[u8]) -> Result<Vec<ZipEntry>, String> {
    if bytes.len() < 22 {
        return Err("ZIP buffer shorter than EOCD record".to_owned());
    }
    let eocd_off = bytes.len() - 22;
    if read_le_u32(bytes, eocd_off)? != END_OF_CENTRAL_DIR_SIG {
        return Err("missing ZIP EOCD signature at buffer end".to_owned());
    }
    let disk_entries = read_le_u16(bytes, eocd_off + 8)?;
    let total_entries = read_le_u16(bytes, eocd_off + 10)?;
    if disk_entries != total_entries {
        return Err("multi-disk ZIP archives are not supported".to_owned());
    }
    let cd_size = usize::try_from(read_le_u32(bytes, eocd_off + 12)?)
        .map_err(|_| "CD size exceeds usize".to_owned())?;
    let cd_off = usize::try_from(read_le_u32(bytes, eocd_off + 16)?)
        .map_err(|_| "CD offset exceeds usize".to_owned())?;
    if cd_off.checked_add(cd_size) != Some(eocd_off) {
        return Err("ZIP central directory does not align with EOCD".to_owned());
    }

    let mut entries = Vec::with_capacity(usize::from(total_entries));
    let mut cursor = cd_off;
    for _ in 0..total_entries {
        if read_le_u32(bytes, cursor)? != CENTRAL_DIR_HEADER_SIG {
            return Err(format!("invalid central directory signature at {cursor}"));
        }
        let flags = read_le_u16(bytes, cursor + 8)?;
        let method = read_le_u16(bytes, cursor + 10)?;
        let dos_time = read_le_u16(bytes, cursor + 12)?;
        let dos_date = read_le_u16(bytes, cursor + 14)?;
        let crc32 = read_le_u32(bytes, cursor + 16)?;
        let comp_size = usize::try_from(read_le_u32(bytes, cursor + 20)?)
            .map_err(|_| "comp_size exceeds usize".to_owned())?;
        let uncomp_size = usize::try_from(read_le_u32(bytes, cursor + 24)?)
            .map_err(|_| "uncomp_size exceeds usize".to_owned())?;
        let name_len = usize::from(read_le_u16(bytes, cursor + 28)?);
        let extra_len = usize::from(read_le_u16(bytes, cursor + 30)?);
        let comment_len = usize::from(read_le_u16(bytes, cursor + 32)?);
        let external_attr = read_le_u32(bytes, cursor + 38)?;
        let local_off = usize::try_from(read_le_u32(bytes, cursor + 42)?)
            .map_err(|_| "local_off exceeds usize".to_owned())?;

        let name_slice = bytes
            .get(cursor + 46..cursor + 46 + name_len)
            .ok_or_else(|| "truncated CD filename".to_owned())?;
        let name = std::str::from_utf8(name_slice)
            .map_err(|err| format!("non-UTF-8 ZIP filename: {err}"))?
            .to_owned();
        cursor += 46 + name_len + extra_len + comment_len;

        // Cross-check local file header.
        if read_le_u32(bytes, local_off)? != LOCAL_FILE_HEADER_SIG {
            return Err(format!("invalid local file header for `{name}`"));
        }
        let l_flags = read_le_u16(bytes, local_off + 6)?;
        let l_method = read_le_u16(bytes, local_off + 8)?;
        let l_time = read_le_u16(bytes, local_off + 10)?;
        let l_date = read_le_u16(bytes, local_off + 12)?;
        let l_crc = read_le_u32(bytes, local_off + 14)?;
        let l_comp = usize::try_from(read_le_u32(bytes, local_off + 18)?)
            .map_err(|_| "local comp size exceeds usize".to_owned())?;
        let l_uncomp = usize::try_from(read_le_u32(bytes, local_off + 22)?)
            .map_err(|_| "local uncomp size exceeds usize".to_owned())?;
        let l_name_len = usize::from(read_le_u16(bytes, local_off + 26)?);
        let l_extra_len = usize::from(read_le_u16(bytes, local_off + 28)?);
        if (
            l_flags, l_method, l_time, l_date, l_crc, l_comp, l_uncomp, l_name_len,
        ) != (
            flags,
            method,
            dos_time,
            dos_date,
            crc32,
            comp_size,
            uncomp_size,
            name_len,
        ) {
            return Err(format!("local header mismatch for `{name}`"));
        }
        let l_name = bytes
            .get(local_off + 30..local_off + 30 + l_name_len)
            .ok_or_else(|| format!("truncated local filename for `{name}`"))?;
        if l_name != name.as_bytes() {
            return Err(format!("local filename bytes mismatch for `{name}`"));
        }
        let payload_start = local_off + 30 + l_name_len + l_extra_len;
        let payload = bytes
            .get(payload_start..payload_start + comp_size)
            .ok_or_else(|| format!("truncated payload for `{name}`"))?;
        let data = match method {
            0 => payload.to_vec(),
            8 => {
                let mut decoder = DeflateDecoder::new(payload);
                let mut out = Vec::with_capacity(uncomp_size);
                decoder
                    .read_to_end(&mut out)
                    .map_err(|err| format!("failed to inflate `{name}`: {err}"))?;
                out
            }
            other => {
                return Err(format!(
                    "unsupported ZIP compression method {other} for `{name}`"
                ));
            }
        };
        if data.len() != uncomp_size {
            return Err(format!(
                "uncompressed size mismatch for `{name}`: expected {uncomp_size}, got {}",
                data.len()
            ));
        }
        let actual_crc = crc32fast::hash(&data);
        if actual_crc != crc32 {
            return Err(format!(
                "CRC32 mismatch for `{name}`: expected {crc32:#010x}, got {actual_crc:#010x}"
            ));
        }

        entries.push(ZipEntry {
            name,
            flags,
            method,
            dos_time,
            dos_date,
            external_attr,
            crc32,
            data,
        });
    }
    if cursor != eocd_off {
        return Err("trailing bytes in ZIP central directory".to_owned());
    }
    Ok(entries)
}

// ---------------------------------------------------------------------------
// Strict pure-Rust XML 1.0 parser
// ---------------------------------------------------------------------------

fn is_xml_1_0_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x1_0000..=0x10_FFFF
    )
}

struct XmlParser<'a> {
    src: &'a str,
    pos: usize,
}

fn parse_xml_1_0(src: &str) -> Result<XmlElement, String> {
    if let Some(bad) = src.chars().find(|&c| !is_xml_1_0_char(c)) {
        return Err(format!(
            "illegal XML 1.0 character U+{:04X}",
            u32::from(bad)
        ));
    }
    let mut p = XmlParser { src, pos: 0 };
    p.skip_ws();
    if p.starts_with("<?xml") {
        let end = p
            .rest()
            .find("?>")
            .ok_or_else(|| "unterminated XML declaration".to_owned())?;
        p.pos += end + 2;
    }
    p.skip_ws();
    let root = p.parse_element()?;
    p.skip_ws();
    if !p.rest().is_empty() {
        return Err(format!(
            "trailing content after root element: `{}`",
            p.rest()
        ));
    }
    Ok(root)
}

impl<'a> XmlParser<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn starts_with(&self, pat: &str) -> bool {
        self.rest().starts_with(pat)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.rest().chars().next() {
            if matches!(ch, ' ' | '\t' | '\n' | '\r') {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_name(&mut self) -> Result<String, String> {
        let start = self.pos;
        for ch in self.rest().chars() {
            if ch.is_ascii_alphanumeric() || matches!(ch, ':' | '_' | '-' | '.') {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(format!("expected XML name at byte {}", self.pos));
        }
        Ok(self.src[start..self.pos].to_owned())
    }

    fn parse_element(&mut self) -> Result<XmlElement, String> {
        if !self.starts_with("<") || self.starts_with("</") {
            return Err(format!("expected `<` at byte {}", self.pos));
        }
        self.pos += 1;
        let name = self.parse_name()?;
        let mut attrs = IndexMap::new();
        loop {
            self.skip_ws();
            if self.starts_with("/>") {
                self.pos += 2;
                return Ok(XmlElement {
                    name,
                    attrs,
                    children: Vec::new(),
                });
            }
            if self.starts_with(">") {
                self.pos += 1;
                break;
            }
            let attr_name = self.parse_name()?;
            self.skip_ws();
            if !self.starts_with("=") {
                return Err(format!("expected `=` after attribute `{attr_name}`"));
            }
            self.pos += 1;
            self.skip_ws();
            let quote = match self.rest().chars().next() {
                Some('"') => '"',
                Some('\'') => '\'',
                _ => return Err(format!("expected quoted value for `{attr_name}`")),
            };
            self.pos += 1;
            let val_start = self.pos;
            let Some(rel_end) = self.rest().find(quote) else {
                return Err(format!("unterminated attribute `{attr_name}`"));
            };
            let raw_val = &self.src[val_start..val_start + rel_end];
            if raw_val.contains('<') {
                return Err(format!("unescaped `<` in attribute `{attr_name}`"));
            }
            self.pos = val_start + rel_end + 1;
            if attrs.contains_key(&attr_name) {
                return Err(format!("duplicate attribute `{attr_name}` on `<{name}>`"));
            }
            attrs.insert(attr_name, unescape_xml(raw_val)?);
        }

        let mut children = Vec::new();
        loop {
            if self.rest().is_empty() {
                return Err(format!("unclosed element `<{name}>`"));
            }
            if self.starts_with("</") {
                self.pos += 2;
                let close_name = self.parse_name()?;
                self.skip_ws();
                if !self.starts_with(">") {
                    return Err(format!("expected `>` closing `</{close_name}`"));
                }
                self.pos += 1;
                if close_name != name {
                    return Err(format!(
                        "mismatched close tag: expected `</{name}>`, got `</{close_name}>`"
                    ));
                }
                return Ok(XmlElement {
                    name,
                    attrs,
                    children,
                });
            }
            if self.starts_with("<") {
                children.push(XmlNode::Element(self.parse_element()?));
            } else {
                let text_start = self.pos;
                let rel_end = self.rest().find('<').unwrap_or(self.rest().len());
                let raw_text = &self.src[text_start..text_start + rel_end];
                self.pos += rel_end;
                children.push(XmlNode::Text(unescape_xml(raw_text)?));
            }
        }
    }
}

fn unescape_xml(raw: &str) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after = &rest[amp_idx + 1..];
        let Some(semi_idx) = after.find(';') else {
            return Err(format!("unescaped `&` in `{raw}`"));
        };
        let entity = &after[..semi_idx];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            num if num.starts_with("#x") || num.starts_with("#X") => {
                let cp = u32::from_str_radix(&num[2..], 16)
                    .map_err(|_| format!("invalid hex char ref `&{entity};`"))?;
                let ch = char::from_u32(cp)
                    .filter(|&c| is_xml_1_0_char(c))
                    .ok_or_else(|| format!("illegal XML char ref `&{entity};`"))?;
                out.push(ch);
            }
            num if num.starts_with('#') => {
                let cp = num[1..]
                    .parse::<u32>()
                    .map_err(|_| format!("invalid dec char ref `&{entity};`"))?;
                let ch = char::from_u32(cp)
                    .filter(|&c| is_xml_1_0_char(c))
                    .ok_or_else(|| format!("illegal XML char ref `&{entity};`"))?;
                out.push(ch);
            }
            other => return Err(format!("unknown XML entity `&{other};`")),
        }
        rest = &after[semi_idx + 1..];
    }
    out.push_str(rest);
    Ok(out)
}
