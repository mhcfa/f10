//! Shared pure-Rust PDF inspector (xref, FlateDecode streams, `/ToUnicode` CMaps, `/Annots`, tokens).

use std::io::Read as _;

use flate2::read::ZlibDecoder;
use indexmap::{IndexMap, IndexSet};

#[derive(Debug)]
pub struct PdfObject {
    pub dict: String,
    pub stream: Option<Vec<u8>>,
}

#[derive(Debug)]
pub struct ParsedPdf {
    pub objects: IndexMap<u32, PdfObject>,
    catalog_id: u32,
    info_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedLinkTarget {
    Uri(String),
    NamedDest(String),
}

#[derive(Debug, Clone)]
pub struct ParsedLinkAnnot {
    pub rect: [f32; 4],
    pub target: ParsedLinkTarget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedXyzDest {
    pub page_obj_id: u32,
    pub x: f32,
    pub y: f32,
    pub zoom: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedOutlineItem {
    pub title: String,
    pub dest: ParsedXyzDest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedNamedDest {
    pub name: String,
    pub dest: ParsedXyzDest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedXObjectDraw {
    pub name: String,
    pub obj_id: u32,
    pub cm: [f32; 6],
}

#[derive(Debug, Clone)]
pub enum StreamToken {
    Name(String),
    Number(f32),
    Str(Vec<u8>),
    ArrayStart,
    ArrayEnd,
    DictStart,
    DictEnd,
    Op(String),
}

impl ParsedPdf {
    pub fn parse(bytes: &[u8]) -> Self {
        let Some(startxref_pos) = find_subslice_rev(bytes, b"startxref") else {
            panic!("missing startxref");
        };
        let after = &bytes[startxref_pos + b"startxref".len()..];
        let Some(xref_offset) = parse_first_usize(after) else {
            panic!("invalid startxref offset");
        };
        assert!(
            bytes[xref_offset..].starts_with(b"xref"),
            "expected xref table at offset {xref_offset}"
        );

        let Some(trailer_rel) = find_subslice(&bytes[xref_offset..], b"trailer") else {
            panic!("missing trailer after xref");
        };
        let Ok(xref_section) = std::str::from_utf8(&bytes[xref_offset..xref_offset + trailer_rel])
        else {
            panic!("xref must be ASCII");
        };
        let mut lines = xref_section.lines();
        assert_eq!(lines.next().map(str::trim), Some("xref"));

        let mut offsets: IndexMap<u32, usize> = IndexMap::new();
        while let Some(header) = lines.next() {
            let header = header.trim();
            if header.is_empty() {
                continue;
            }
            let parts: Vec<&str> = header.split_whitespace().collect();
            assert_eq!(
                parts.len(),
                2,
                "unexpected xref subsection header: {header}"
            );
            let Ok(start_id) = parts[0].parse::<u32>() else {
                panic!("bad xref start id: {}", parts[0]);
            };
            let Ok(count) = parts[1].parse::<u32>() else {
                panic!("bad xref count: {}", parts[1]);
            };
            for i in 0..count {
                let Some(entry) = lines.next() else {
                    panic!("missing xref entry");
                };
                let fields: Vec<&str> = entry.split_whitespace().collect();
                assert_eq!(fields.len(), 3, "unexpected xref entry: {entry}");
                if fields[2] == "n" {
                    let Ok(obj_offset) = fields[0].parse::<usize>() else {
                        panic!("bad xref offset: {}", fields[0]);
                    };
                    offsets.insert(start_id + i, obj_offset);
                }
            }
        }

        let trailer_start = xref_offset + trailer_rel + b"trailer".len();
        let Some((trailer_dict, _)) = extract_top_dict(&bytes[trailer_start..]) else {
            panic!("missing trailer dict");
        };
        let Some(catalog_id) = extract_ref(&trailer_dict, "Root") else {
            panic!("missing /Root in trailer");
        };
        let info_id = extract_ref(&trailer_dict, "Info");

        let mut objects = IndexMap::with_capacity(offsets.len());
        for (obj_id, offset) in offsets {
            let slice = &bytes[offset..];
            let header = format!("{obj_id} 0 obj");
            assert!(
                slice.starts_with(header.as_bytes()),
                "expected `{header}` at offset {offset}"
            );
            let body = &slice[header.len()..];
            let obj = if let Some((dict, after_dict)) = extract_top_dict(body) {
                let trimmed = skip_ws(body, after_dict);
                let stream = if body[trimmed..].starts_with(b"stream") {
                    let mut stream_pos = trimmed + b"stream".len();
                    if body.get(stream_pos) == Some(&b'\r') {
                        stream_pos += 1;
                    }
                    if body.get(stream_pos) == Some(&b'\n') {
                        stream_pos += 1;
                    }
                    let Some(length) = extract_usize(&dict, "Length") else {
                        panic!("stream object {obj_id} missing integer /Length");
                    };
                    let raw = &body[stream_pos..stream_pos + length];
                    let decoded = if has_flate_filter(&dict) {
                        let mut decoder = ZlibDecoder::new(raw);
                        let mut out = Vec::new();
                        if let Err(err) = decoder.read_to_end(&mut out) {
                            panic!("failed to FlateDecode PDF stream {obj_id}: {err}");
                        }
                        out
                    } else {
                        raw.to_vec()
                    };
                    Some(decoded)
                } else {
                    None
                };
                PdfObject { dict, stream }
            } else {
                let Some(end_pos) = find_subslice(body, b"endobj") else {
                    panic!("missing endobj for object {obj_id}");
                };
                PdfObject {
                    dict: String::from_utf8_lossy(&body[..end_pos]).trim().to_owned(),
                    stream: None,
                }
            };
            objects.insert(obj_id, obj);
        }

        Self {
            objects,
            catalog_id,
            info_id,
        }
    }

    pub fn obj(&self, id: u32) -> &PdfObject {
        let Some(obj) = self.objects.get(&id) else {
            panic!("missing PDF object {id}");
        };
        obj
    }

    fn catalog(&self) -> &PdfObject {
        self.obj(self.catalog_id)
    }

    pub fn info_dict(&self) -> Option<&str> {
        self.info_id.map(|id| self.obj(id).dict.as_str())
    }

    pub fn xmp_xml(&self) -> Option<String> {
        let meta_id = extract_ref(&self.catalog().dict, "Metadata")?;
        let bytes = self.obj(meta_id).stream.as_ref()?;
        match String::from_utf8(bytes.clone()) {
            Ok(xml) => Some(xml),
            Err(err) => panic!("XMP metadata must be valid UTF-8: {err}"),
        }
    }

    pub fn page_ids(&self) -> Vec<u32> {
        let Some(pages_id) = extract_ref(&self.catalog().dict, "Pages") else {
            panic!("missing /Pages in catalog");
        };
        let mut out = Vec::new();
        self.collect_page_ids(pages_id, &mut out);
        out
    }

    fn collect_page_ids(&self, tree_id: u32, out: &mut Vec<u32>) {
        let dict = &self.obj(tree_id).dict;
        for kid in extract_refs_array(dict, "Kids") {
            let kid_dict = &self.obj(kid).dict;
            if extract_name_value(kid_dict, "Type") == Some("Pages") {
                self.collect_page_ids(kid, out);
            } else {
                out.push(kid);
            }
        }
    }

    pub fn page_media_box(&self, page_id: u32) -> [f32; 4] {
        let nums = extract_f32_array(&self.obj(page_id).dict, "MediaBox");
        assert_eq!(nums.len(), 4, "expected 4-element MediaBox, got {nums:?}");
        [nums[0], nums[1], nums[2], nums[3]]
    }

    pub fn page_labels(&self) -> Option<Vec<(usize, String)>> {
        let labels_id = extract_ref(&self.catalog().dict, "PageLabels")?;
        let dict = &self.obj(labels_id).dict;
        let nums_raw = extract_bracketed_value(dict, "Nums")?;
        let tokens: Vec<&str> = nums_raw.split_whitespace().collect();
        let mut result = Vec::new();
        let mut i = 0;
        while i + 3 < tokens.len() {
            let Ok(page_idx) = tokens[i].parse::<usize>() else {
                panic!("bad page label index: {}", tokens[i]);
            };
            let Ok(obj_id) = tokens[i + 1].parse::<u32>() else {
                panic!("bad page label object ref: {}", tokens[i + 1]);
            };
            assert_eq!(tokens[i + 2], "0");
            assert_eq!(tokens[i + 3], "R");
            let label_dict = &self.obj(obj_id).dict;
            let prefix = extract_text_value(label_dict, "P").unwrap_or_default();
            result.push((page_idx, prefix));
            i += 4;
        }
        Some(result)
    }

    pub fn page_content_stream(&self, page_id: u32) -> String {
        let Some(contents_id) = extract_ref(&self.obj(page_id).dict, "Contents") else {
            panic!("missing /Contents on page {page_id}");
        };
        let Some(stream) = self.obj(contents_id).stream.as_ref() else {
            panic!("page {page_id} /Contents must be a stream");
        };
        String::from_utf8_lossy(stream).into_owned()
    }

    pub fn resolve_resources_dict(&self, owner_dict: &str) -> String {
        if let Some(res_id) = extract_ref(owner_dict, "Resources") {
            return self.obj(res_id).dict.clone();
        }
        extract_subdict(owner_dict, "Resources").unwrap_or_default()
    }

    pub fn font_cmaps_from_resources(
        &self,
        resources_dict: &str,
    ) -> IndexMap<String, IndexMap<u16, String>> {
        let mut out = IndexMap::new();
        let Some(font_dict) = extract_subdict(resources_dict, "Font") else {
            return out;
        };
        for (name, font_id) in extract_named_refs(&font_dict) {
            let fdict = &self.obj(font_id).dict;
            if let Some(tounicode_id) = extract_ref(fdict, "ToUnicode")
                && let Some(cmap_bytes) = &self.obj(tounicode_id).stream
            {
                out.insert(name, parse_to_unicode_cmap(cmap_bytes));
            }
        }
        out
    }

    pub fn xobjects_from_resources(&self, resources_dict: &str) -> IndexMap<String, u32> {
        let Some(xobj_dict) = extract_subdict(resources_dict, "XObject") else {
            return IndexMap::new();
        };
        extract_named_refs(&xobj_dict).into_iter().collect()
    }

    pub fn extract_page_text(&self, page_id: u32) -> String {
        self.extract_page_text_inner(page_id, false)
    }

    pub fn extract_page_text_allowing_notdef(&self, page_id: u32) -> String {
        self.extract_page_text_inner(page_id, true)
    }

    fn extract_page_text_inner(&self, page_id: u32, allow_notdef: bool) -> String {
        let page_dict = &self.obj(page_id).dict;
        let Some(contents_id) = extract_ref(page_dict, "Contents") else {
            panic!("missing /Contents on page {page_id}");
        };
        let Some(stream) = self.obj(contents_id).stream.as_ref() else {
            panic!("missing content stream on page {page_id}");
        };
        let resources = self.resolve_resources_dict(page_dict);
        let mut out = String::new();
        self.extract_stream_text(stream, &resources, allow_notdef, &mut out);
        out
    }

    fn extract_stream_text(
        &self,
        stream: &[u8],
        resources: &str,
        allow_notdef: bool,
        out: &mut String,
    ) {
        let cmaps = self.font_cmaps_from_resources(resources);
        let xobjects = self.xobjects_from_resources(resources);
        let tokens = tokenize_content_stream(stream);
        let mut operands: Vec<StreamToken> = Vec::new();
        let mut active_font: Option<String> = None;
        let mut bdc_depth = 0_usize;
        let mut actual_text_depth: Option<usize> = None;

        for tok in tokens {
            match tok {
                StreamToken::Op(op) => {
                    match op.as_str() {
                        "Tf" => {
                            if operands.len() >= 2
                                && let StreamToken::Name(name) = &operands[operands.len() - 2]
                            {
                                active_font = Some(name.clone());
                            }
                        }
                        "BDC" => {
                            bdc_depth += 1;
                            if actual_text_depth.is_none()
                                && let Some(actual) = extract_actual_text_from_operands(&operands)
                            {
                                out.push_str(&actual);
                                actual_text_depth = Some(bdc_depth);
                            }
                        }
                        "BMC" => {
                            bdc_depth += 1;
                        }
                        "EMC" => {
                            if actual_text_depth == Some(bdc_depth) {
                                actual_text_depth = None;
                            }
                            bdc_depth = bdc_depth.saturating_sub(1);
                        }
                        "Tj" => {
                            if actual_text_depth.is_none()
                                && let Some(font_name) = &active_font
                                && let Some(cmap) = cmaps.get(font_name)
                                && let Some(StreamToken::Str(raw)) = operands.last()
                            {
                                decode_cid_string(raw, cmap, allow_notdef, out);
                            }
                        }
                        "TJ" => {
                            if actual_text_depth.is_none()
                                && let Some(font_name) = &active_font
                                && let Some(cmap) = cmaps.get(font_name)
                            {
                                for operand in &operands {
                                    if let StreamToken::Str(raw) = operand {
                                        decode_cid_string(raw, cmap, allow_notdef, out);
                                    }
                                }
                            }
                        }
                        "Do" => {
                            if let Some(StreamToken::Name(name)) = operands.last()
                                && let Some(&xobj_id) = xobjects.get(name)
                            {
                                let xobj = self.obj(xobj_id);
                                if extract_name_value(&xobj.dict, "Subtype") == Some("Form")
                                    && let Some(xstream) = &xobj.stream
                                {
                                    let xres = self.resolve_resources_dict(&xobj.dict);
                                    self.extract_stream_text(xstream, &xres, allow_notdef, out);
                                }
                            }
                        }
                        _ => {}
                    }
                    operands.clear();
                }
                other => operands.push(other),
            }
        }
    }

    pub fn page_link_annotations(&self, page_id: u32) -> Vec<ParsedLinkAnnot> {
        let page_dict = &self.obj(page_id).dict;
        let mut out = Vec::new();
        for annot_id in extract_refs_array(page_dict, "Annots") {
            let dict = &self.obj(annot_id).dict;
            assert_eq!(
                extract_name_value(dict, "Subtype"),
                Some("Link"),
                "expected /Subtype /Link, got: {dict}"
            );
            let rect_vec = extract_f32_array(dict, "Rect");
            assert_eq!(rect_vec.len(), 4);

            let has_action = find_top_level_key_value_start(dict, "A").is_some();
            let has_dest = find_top_level_key_value_start(dict, "Dest").is_some();
            assert!(
                has_action ^ has_dest,
                "link annotation must contain exactly one of /A or /Dest: {dict}"
            );

            let target = if has_action {
                let Some(action) = extract_subdict(dict, "A") else {
                    panic!("link annotation /A is not a dictionary: {dict}");
                };
                assert_eq!(
                    extract_name_value(&action, "S"),
                    Some("URI"),
                    "expected /S /URI in {action}"
                );
                let Some(uri) = extract_text_value(&action, "URI") else {
                    panic!("missing /URI in {action}");
                };
                ParsedLinkTarget::Uri(uri)
            } else {
                let Some(raw_bytes) = extract_string_bytes(dict, "Dest") else {
                    panic!("link annotation /Dest must be a string: {dict}");
                };
                let Ok(name) = String::from_utf8(raw_bytes) else {
                    panic!("named destination /Dest must be valid UTF-8: {dict}");
                };
                ParsedLinkTarget::NamedDest(name)
            };

            out.push(ParsedLinkAnnot {
                rect: [rect_vec[0], rect_vec[1], rect_vec[2], rect_vec[3]],
                target,
            });
        }
        out
    }

    pub fn outlines(&self) -> Option<Vec<ParsedOutlineItem>> {
        let catalog_dict = &self.catalog().dict;
        let outlines_id = match extract_ref(catalog_dict, "Outlines") {
            Some(id) => id,
            None => {
                assert!(
                    find_top_level_key_value_start(catalog_dict, "Outlines").is_none(),
                    "unexpected non-reference /Outlines in catalog: {catalog_dict}"
                );
                return None;
            }
        };

        let root_dict = &self.obj(outlines_id).dict;
        let expected_count = extract_usize(root_dict, "Count");
        let Some(first_id) = extract_ref(root_dict, "First") else {
            return Some(Vec::new());
        };
        let last_id = extract_ref(root_dict, "Last");

        let mut items = Vec::new();
        let mut visited = IndexSet::new();
        let mut prev_id: Option<u32> = None;
        let mut current = Some(first_id);

        while let Some(item_id) = current {
            assert!(
                visited.insert(item_id),
                "cycle detected in /Outlines at object {item_id}"
            );
            let item_dict = &self.obj(item_id).dict;
            assert_eq!(
                extract_ref(item_dict, "Parent"),
                Some(outlines_id),
                "outline item {item_id} /Parent mismatch: {item_dict}"
            );
            assert_eq!(
                extract_ref(item_dict, "Prev"),
                prev_id,
                "outline item {item_id} /Prev mismatch: {item_dict}"
            );
            let Some(title) = extract_text_value(item_dict, "Title") else {
                panic!("outline item {item_id} missing /Title: {item_dict}");
            };
            let dest = self.resolve_xyz_dest_entry(item_dict, "Dest");
            items.push(ParsedOutlineItem { title, dest });

            let next = extract_ref(item_dict, "Next");
            if next.is_none()
                && let Some(expected_last) = last_id
            {
                assert_eq!(
                    item_id, expected_last,
                    "outline traversal ended at {item_id}, expected /Last {expected_last}"
                );
            }
            prev_id = Some(item_id);
            current = next;
        }

        if let Some(count) = expected_count {
            assert_eq!(
                items.len(),
                count,
                "outline /Count ({count}) does not match item count ({})",
                items.len()
            );
        }

        Some(items)
    }

    pub fn has_names_dict(&self) -> bool {
        find_top_level_key_value_start(&self.catalog().dict, "Names").is_some()
    }

    pub fn named_destinations(&self) -> Option<Vec<ParsedNamedDest>> {
        let catalog_dict = &self.catalog().dict;
        let names_dict = if let Some(sub) = extract_subdict(catalog_dict, "Names") {
            sub
        } else {
            let names_id = extract_ref(catalog_dict, "Names")?;
            self.obj(names_id).dict.clone()
        };

        let dests_dict = if let Some(sub) = extract_subdict(&names_dict, "Dests") {
            sub
        } else {
            let dests_id = extract_ref(&names_dict, "Dests")?;
            self.obj(dests_id).dict.clone()
        };

        let Some(names_array) = extract_bracketed_value(&dests_dict, "Names") else {
            panic!("missing /Names array inside /Names /Dests: {dests_dict}");
        };

        let bytes = names_array.as_bytes();
        let mut i = 0;
        let mut out = Vec::new();
        while i < bytes.len() {
            i = skip_ws(bytes, i);
            if i >= bytes.len() {
                break;
            }
            let (raw_key, after_key) = match bytes[i] {
                b'(' => parse_literal_string(bytes, i),
                b'<' if !bytes[i..].starts_with(b"<<") => parse_hex_string(bytes, i),
                other => {
                    panic!(
                        "expected string key in /Names /Dests array, found `{}` in `{names_array}`",
                        other as char
                    );
                }
            };
            let Ok(name) = String::from_utf8(raw_key) else {
                panic!("named destination key must be valid UTF-8 in `{names_array}`");
            };

            let val_start = skip_ws(bytes, after_key);
            let val_end = skip_pdf_value(bytes, val_start);
            let val_str = names_array[val_start..val_end].trim();
            let dest = self.resolve_xyz_dest_value(val_str);
            out.push(ParsedNamedDest { name, dest });
            i = val_end;
        }
        Some(out)
    }

    fn resolve_xyz_dest_entry(&self, dict: &str, key: &str) -> ParsedXyzDest {
        if let Some(dest_id) = extract_ref(dict, key) {
            return parse_xyz_dest_array(&self.obj(dest_id).dict);
        }
        if let Some(inline) = extract_bracketed_value(dict, key) {
            return parse_xyz_dest_array(&format!("[{inline}]"));
        }
        panic!("missing /{key} destination in {dict}");
    }

    fn resolve_xyz_dest_value(&self, val_str: &str) -> ParsedXyzDest {
        if val_str.starts_with('[') {
            return parse_xyz_dest_array(val_str);
        }
        let parts: Vec<&str> = val_str.split_whitespace().collect();
        if parts.len() == 3
            && parts[1] == "0"
            && parts[2] == "R"
            && let Ok(dest_id) = parts[0].parse::<u32>()
        {
            return parse_xyz_dest_array(&self.obj(dest_id).dict);
        }
        panic!("unexpected destination value `{val_str}`");
    }

    pub fn count_objects_with_name(&self, key: &str, expected: &str) -> usize {
        self.objects
            .values()
            .filter(|obj| extract_name_value(&obj.dict, key) == Some(expected))
            .count()
    }

    pub fn count_objects_with_key(&self, key: &str) -> usize {
        self.objects
            .values()
            .filter(|obj| find_top_level_key_value_start(&obj.dict, key).is_some())
            .count()
    }

    pub fn count_objects_with_int(&self, key: &str, expected: usize) -> usize {
        self.objects
            .values()
            .filter(|obj| extract_usize(&obj.dict, key) == Some(expected))
            .count()
    }

    pub fn image_xobject_ids(&self) -> Vec<u32> {
        self.objects
            .iter()
            .filter_map(|(&id, obj)| {
                (extract_name_value(&obj.dict, "Subtype") == Some("Image")).then_some(id)
            })
            .collect()
    }

    pub fn form_xobject_ids(&self) -> Vec<u32> {
        self.objects
            .iter()
            .filter_map(|(&id, obj)| {
                (extract_name_value(&obj.dict, "Subtype") == Some("Form")).then_some(id)
            })
            .collect()
    }

    /// Returns `(cid_obj_id, subtype, embedded_font_stream_bytes)` for every embedded CIDFont object.
    pub fn cid_font_streams(&self) -> Vec<(u32, &'static str, Vec<u8>)> {
        let mut out = Vec::new();
        for (&id, obj) in &self.objects {
            let subtype = match extract_name_value(&obj.dict, "Subtype") {
                Some("CIDFontType2") => "CIDFontType2",
                Some("CIDFontType0") => "CIDFontType0",
                _ => continue,
            };
            let Some(desc_id) = extract_ref(&obj.dict, "FontDescriptor") else {
                panic!("CIDFont {id} missing /FontDescriptor: {}", obj.dict);
            };
            let desc_dict = &self.obj(desc_id).dict;
            let stream_id = extract_ref(desc_dict, "FontFile2")
                .or_else(|| extract_ref(desc_dict, "FontFile3"))
                .unwrap_or_else(|| {
                    panic!("FontDescriptor {desc_id} missing /FontFile2 or /FontFile3: {desc_dict}")
                });
            let Some(stream) = &self.obj(stream_id).stream else {
                panic!("font stream object {stream_id} has no stream payload");
            };
            out.push((id, subtype, stream.clone()));
        }
        out
    }

    pub fn xobject_draw_ops(&self, page_id: u32) -> Vec<ParsedXObjectDraw> {
        let page_dict = &self.obj(page_id).dict;
        let Some(contents_id) = extract_ref(page_dict, "Contents") else {
            panic!("missing /Contents on page {page_id}");
        };
        let Some(stream) = self.obj(contents_id).stream.as_ref() else {
            panic!("missing content stream on page {page_id}");
        };
        let resources = self.resolve_resources_dict(page_dict);
        let xobjects = self.xobjects_from_resources(&resources);
        let tokens = tokenize_content_stream(stream);
        let mut operands: Vec<StreamToken> = Vec::new();
        let mut ctm: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let mut stack: Vec<[f32; 6]> = Vec::new();
        let mut out = Vec::new();

        for tok in tokens {
            match tok {
                StreamToken::Op(op) => {
                    match op.as_str() {
                        "q" => stack.push(ctm),
                        "Q" => {
                            if let Some(prev) = stack.pop() {
                                ctm = prev;
                            }
                        }
                        "cm" => {
                            if operands.len() >= 6 {
                                let base = operands.len() - 6;
                                if let (
                                    StreamToken::Number(a),
                                    StreamToken::Number(b),
                                    StreamToken::Number(c),
                                    StreamToken::Number(d),
                                    StreamToken::Number(e),
                                    StreamToken::Number(f),
                                ) = (
                                    &operands[base],
                                    &operands[base + 1],
                                    &operands[base + 2],
                                    &operands[base + 3],
                                    &operands[base + 4],
                                    &operands[base + 5],
                                ) {
                                    // PDF `cm` pre-concatenates M onto CTM: CTM' = M * CTM
                                    // where row vectors transform as [x y 1] * M * CTM.
                                    ctm = concat_pdf_matrix([*a, *b, *c, *d, *e, *f], ctm);
                                }
                            }
                        }
                        "Do" => {
                            if let Some(StreamToken::Name(name)) = operands.last()
                                && let Some(&obj_id) = xobjects.get(name)
                            {
                                out.push(ParsedXObjectDraw {
                                    name: name.clone(),
                                    obj_id,
                                    cm: ctm,
                                });
                            }
                        }
                        _ => {}
                    }
                    operands.clear();
                }
                other => operands.push(other),
            }
        }
        out
    }
}

fn concat_pdf_matrix(m: [f32; 6], ctm: [f32; 6]) -> [f32; 6] {
    let [a1, b1, c1, d1, e1, f1] = m;
    let [a2, b2, c2, d2, e2, f2] = ctm;
    [
        a1 * a2 + b1 * c2,
        a1 * b2 + b1 * d2,
        c1 * a2 + d1 * c2,
        c1 * b2 + d1 * d2,
        e1 * a2 + f1 * c2 + e2,
        e1 * b2 + f1 * d2 + f2,
    ]
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn find_subslice_rev(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .rposition(|window| window == needle)
}

fn skip_ws(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}

fn parse_first_usize(bytes: &[u8]) -> Option<usize> {
    let mut pos = skip_ws(bytes, 0);
    let start = pos;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        pos += 1;
    }
    std::str::from_utf8(&bytes[start..pos]).ok()?.parse().ok()
}

fn extract_top_dict(bytes: &[u8]) -> Option<(String, usize)> {
    let start = skip_ws(bytes, 0);
    if !bytes[start..].starts_with(b"<<") {
        return None;
    }
    let mut depth = 0_usize;
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            let (_, next) = parse_literal_string(bytes, i);
            i = next;
            continue;
        }
        if bytes[i..].starts_with(b"<<") {
            depth += 1;
            i += 2;
            continue;
        }
        if bytes[i..].starts_with(b">>") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return Some((String::from_utf8_lossy(&bytes[start..i]).into_owned(), i));
            }
            continue;
        }
        i += 1;
    }
    None
}

fn parse_literal_string(bytes: &[u8], start: usize) -> (Vec<u8>, usize) {
    assert_eq!(bytes[start], b'(');
    let mut out = Vec::new();
    let mut depth = 1_usize;
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() {
            i += 1;
            match bytes[i] {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'b' => out.push(0x08),
                b'f' => out.push(0x0C),
                b'(' => out.push(b'('),
                b')' => out.push(b')'),
                b'\\' => out.push(b'\\'),
                b'\r' => {
                    if bytes.get(i + 1) == Some(&b'\n') {
                        i += 1;
                    }
                }
                b'\n' => {}
                d @ b'0'..=b'7' => {
                    let mut val = u32::from(d - b'0');
                    for _ in 0..2 {
                        if let Some(&next) = bytes.get(i + 1)
                            && (b'0'..=b'7').contains(&next)
                        {
                            i += 1;
                            val = val * 8 + u32::from(next - b'0');
                        } else {
                            break;
                        }
                    }
                    out.push((val & 0xFF) as u8);
                }
                other => out.push(other),
            }
            i += 1;
            continue;
        }
        if b == b'(' {
            depth += 1;
            out.push(b);
        } else if b == b')' {
            depth -= 1;
            if depth == 0 {
                return (out, i + 1);
            }
            out.push(b);
        } else {
            out.push(b);
        }
        i += 1;
    }
    (out, i)
}

fn parse_hex_string(bytes: &[u8], start: usize) -> (Vec<u8>, usize) {
    assert_eq!(bytes[start], b'<');
    let mut nibbles = Vec::new();
    let mut i = start + 1;
    while i < bytes.len() && bytes[i] != b'>' {
        let b = bytes[i];
        if !b.is_ascii_whitespace() {
            let val = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                _ => panic!("invalid hex digit in PDF hex string: {}", b as char),
            };
            nibbles.push(val);
        }
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'>' {
        i += 1;
    }
    if nibbles.len() % 2 == 1 {
        nibbles.push(0);
    }
    let out = nibbles
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[hi, lo]| (hi << 4) | lo)
        .collect();
    (out, i)
}

fn decode_pdf_text_bytes(raw: &[u8]) -> String {
    if raw.starts_with(&[0xFE, 0xFF]) {
        let units: Vec<u16> = raw[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_be_bytes(pair))
            .collect();
        char::decode_utf16(units)
            .map(|res| match res {
                Ok(ch) => ch,
                Err(err) => panic!("invalid UTF-16BE PDF text string: {err}"),
            })
            .collect()
    } else {
        raw.iter().map(|&b| char::from(b)).collect()
    }
}

/// Skips one PDF dictionary value (dict, array, string, name, indirect ref `N G R`, or scalar).
fn skip_pdf_value(bytes: &[u8], start: usize) -> usize {
    let i = skip_ws(bytes, start);
    let Some(&b) = bytes.get(i) else {
        return i;
    };
    if bytes[i..].starts_with(b"<<") {
        if let Some((_, end)) = extract_top_dict(&bytes[i..]) {
            return i + end;
        }
        return bytes.len();
    }
    if b == b'[' {
        let mut depth = 0_usize;
        let mut pos = i;
        while pos < bytes.len() {
            if bytes[pos] == b'(' {
                let (_, next) = parse_literal_string(bytes, pos);
                pos = next;
                continue;
            }
            if bytes[pos] == b'[' {
                depth += 1;
            } else if bytes[pos] == b']' {
                depth -= 1;
                if depth == 0 {
                    return pos + 1;
                }
            }
            pos += 1;
        }
        return bytes.len();
    }
    if b == b'(' {
        return parse_literal_string(bytes, i).1;
    }
    if b == b'<' {
        return parse_hex_string(bytes, i).1;
    }
    if b == b'/' {
        let mut end = i + 1;
        while end < bytes.len() && !is_pdf_delimiter_or_ws(bytes[end]) {
            end += 1;
        }
        return end;
    }

    // Scalar or indirect reference (`<int> <int> R`).
    let mut end1 = i;
    while end1 < bytes.len() && !is_pdf_delimiter_or_ws(bytes[end1]) {
        end1 += 1;
    }
    let s2 = skip_ws(bytes, end1);
    let mut end2 = s2;
    while end2 < bytes.len() && !is_pdf_delimiter_or_ws(bytes[end2]) {
        end2 += 1;
    }
    let s3 = skip_ws(bytes, end2);
    let mut end3 = s3;
    while end3 < bytes.len() && !is_pdf_delimiter_or_ws(bytes[end3]) {
        end3 += 1;
    }
    if &bytes[s3..end3] == b"R"
        && bytes[i..end1].iter().all(u8::is_ascii_digit)
        && !bytes[i..end1].is_empty()
        && bytes[s2..end2].iter().all(u8::is_ascii_digit)
        && !bytes[s2..end2].is_empty()
    {
        return end3;
    }
    end1
}

/// Finds the byte offset of the value following top-level `/key` inside a `<< ... >>` dict.
pub fn find_top_level_key_value_start(dict: &str, key: &str) -> Option<usize> {
    let bytes = dict.as_bytes();
    let mut i = skip_ws(bytes, 0);
    if !bytes[i..].starts_with(b"<<") {
        return None;
    }
    i += 2;

    while i < bytes.len() {
        i = skip_ws(bytes, i);
        if bytes[i..].starts_with(b">>") {
            break;
        }
        if bytes.get(i) != Some(&b'/') {
            i = skip_pdf_value(bytes, i);
            continue;
        }
        let name_start = i + 1;
        let mut name_end = name_start;
        while name_end < bytes.len() && !is_pdf_delimiter_or_ws(bytes[name_end]) {
            name_end += 1;
        }
        let val_start = skip_ws(bytes, name_end);
        if &dict[name_start..name_end] == key {
            return Some(val_start);
        }
        i = skip_pdf_value(bytes, val_start);
    }
    None
}

pub fn is_pdf_delimiter_or_ws(b: u8) -> bool {
    b.is_ascii_whitespace()
        || matches!(
            b,
            b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
        )
}

fn extract_ref(dict: &str, key: &str) -> Option<u32> {
    let start = find_top_level_key_value_start(dict, key)?;
    let rest = &dict[start..];
    let mut parts = rest.split_whitespace();
    let num: u32 = parts.next()?.parse().ok()?;
    let generation: u32 = parts.next()?.parse().ok()?;
    let r = parts.next()?;
    (generation == 0 && r.starts_with('R')).then_some(num)
}

pub fn extract_usize(dict: &str, key: &str) -> Option<usize> {
    let start = find_top_level_key_value_start(dict, key)?;
    parse_first_usize(&dict.as_bytes()[start..])
}

pub fn extract_name_value<'a>(dict: &'a str, key: &str) -> Option<&'a str> {
    let start = find_top_level_key_value_start(dict, key)?;
    let bytes = dict.as_bytes();
    if bytes.get(start) != Some(&b'/') {
        return None;
    }
    let name_start = start + 1;
    let mut name_end = name_start;
    while name_end < bytes.len() && !is_pdf_delimiter_or_ws(bytes[name_end]) {
        name_end += 1;
    }
    Some(&dict[name_start..name_end])
}

fn has_flate_filter(dict: &str) -> bool {
    extract_name_value(dict, "Filter") == Some("FlateDecode")
        || extract_bracketed_value(dict, "Filter").is_some_and(|val| val.contains("/FlateDecode"))
}

fn extract_subdict(dict: &str, key: &str) -> Option<String> {
    let start = find_top_level_key_value_start(dict, key)?;
    extract_top_dict(&dict.as_bytes()[start..]).map(|(sub, _)| sub)
}

fn extract_bracketed_value<'a>(dict: &'a str, key: &str) -> Option<&'a str> {
    let start = find_top_level_key_value_start(dict, key)?;
    let bytes = dict.as_bytes();
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut depth = 0_usize;
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            let (_, next) = parse_literal_string(bytes, i);
            i = next;
            continue;
        }
        if bytes[i] == b'[' {
            depth += 1;
        } else if bytes[i] == b']' {
            depth -= 1;
            if depth == 0 {
                return Some(&dict[start + 1..i]);
            }
        }
        i += 1;
    }
    None
}

fn extract_refs_array(dict: &str, key: &str) -> Vec<u32> {
    let Some(inner) = extract_bracketed_value(dict, key) else {
        return Vec::new();
    };
    let tokens: Vec<&str> = inner.split_whitespace().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 2 < tokens.len() {
        if let (Ok(id), "0", "R") = (tokens[i].parse::<u32>(), tokens[i + 1], tokens[i + 2]) {
            out.push(id);
            i += 3;
        } else {
            i += 1;
        }
    }
    out
}

pub fn extract_f32_array(dict: &str, key: &str) -> Vec<f32> {
    let Some(inner) = extract_bracketed_value(dict, key) else {
        return Vec::new();
    };
    inner
        .split_whitespace()
        .filter_map(|tok| tok.parse::<f32>().ok())
        .collect()
}

fn extract_string_bytes(dict: &str, key: &str) -> Option<Vec<u8>> {
    let start = find_top_level_key_value_start(dict, key)?;
    let bytes = dict.as_bytes();
    match bytes.get(start)? {
        b'(' => Some(parse_literal_string(bytes, start).0),
        b'<' if !bytes[start..].starts_with(b"<<") => Some(parse_hex_string(bytes, start).0),
        _ => None,
    }
}

pub fn extract_text_value(dict: &str, key: &str) -> Option<String> {
    extract_string_bytes(dict, key).map(|raw| decode_pdf_text_bytes(&raw))
}

fn parse_xyz_dest_array(raw: &str) -> ParsedXyzDest {
    let trimmed = raw.trim();
    let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        panic!("expected bracketed XYZ destination array, got `{raw}`");
    };
    let bytes = inner.as_bytes();
    let mut tokens: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        i = skip_ws(bytes, i);
        if i >= bytes.len() {
            break;
        }
        let start = i;
        if bytes[i] == b'/' {
            i += 1;
        }
        while i < bytes.len() && !is_pdf_delimiter_or_ws(bytes[i]) {
            i += 1;
        }
        if i == start {
            panic!(
                "unexpected delimiter `{}` in XYZ destination `{raw}`",
                bytes[i] as char
            );
        }
        tokens.push(&inner[start..i]);
    }
    assert_eq!(
        tokens.len(),
        7,
        "expected `[<page> 0 R /XYZ <x> <y> <zoom>]`, got `{raw}`"
    );
    let Ok(page_obj_id) = tokens[0].parse::<u32>() else {
        panic!("bad destination page object id in `{raw}`");
    };
    assert_eq!(tokens[1], "0", "bad destination generation in `{raw}`");
    assert_eq!(tokens[2], "R", "bad destination ref marker in `{raw}`");
    assert_eq!(tokens[3], "/XYZ", "expected /XYZ destination in `{raw}`");
    let Ok(x) = tokens[4].parse::<f32>() else {
        panic!("bad XYZ x coordinate in `{raw}`");
    };
    let Ok(y) = tokens[5].parse::<f32>() else {
        panic!("bad XYZ y coordinate in `{raw}`");
    };
    let zoom = if tokens[6] == "null" {
        None
    } else {
        let Ok(z) = tokens[6].parse::<f32>() else {
            panic!("bad XYZ zoom in `{raw}`");
        };
        Some(z)
    };
    ParsedXyzDest {
        page_obj_id,
        x,
        y,
        zoom,
    }
}

fn extract_named_refs(dict: &str) -> Vec<(String, u32)> {
    let bytes = dict.as_bytes();
    let mut i = skip_ws(bytes, 0);
    if !bytes[i..].starts_with(b"<<") {
        return Vec::new();
    }
    i += 2;
    let mut out = Vec::new();
    while i < bytes.len() {
        i = skip_ws(bytes, i);
        if bytes[i..].starts_with(b">>") {
            break;
        }
        if bytes[i] == b'/' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && !is_pdf_delimiter_or_ws(bytes[end]) {
                end += 1;
            }
            let name = dict[start..end].to_owned();
            let mut parts = dict[end..].split_whitespace();
            if let (Some(id_s), Some("0"), Some(r_tok)) = (parts.next(), parts.next(), parts.next())
                && r_tok.starts_with('R')
                && let Ok(id) = id_s.parse::<u32>()
            {
                out.push((name, id));
            }
            i = skip_pdf_value(bytes, end);
        } else {
            i += 1;
        }
    }
    out
}

fn decode_utf16be_hex(hex: &str) -> String {
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| match u8::from_str_radix(&hex[i..i + 2], 16) {
            Ok(b) => b,
            Err(err) => panic!("invalid hex pair in CMap `{hex}`: {err}"),
        })
        .collect();
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_be_bytes(pair))
        .collect();
    char::decode_utf16(units)
        .map(|res| match res {
            Ok(ch) => ch,
            Err(err) => panic!("invalid UTF-16BE in ToUnicode CMap: {err}"),
        })
        .collect()
}

fn parse_to_unicode_cmap(cmap_bytes: &[u8]) -> IndexMap<u16, String> {
    let text = String::from_utf8_lossy(cmap_bytes);
    let mut map = IndexMap::new();
    let mut in_bfchar = false;
    let mut in_bfrange = false;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.ends_with("beginbfchar") {
            in_bfchar = true;
            continue;
        }
        if line == "endbfchar" {
            in_bfchar = false;
            continue;
        }
        if line.ends_with("beginbfrange") {
            in_bfrange = true;
            continue;
        }
        if line == "endbfrange" {
            in_bfrange = false;
            continue;
        }

        if in_bfchar {
            let hexes = extract_angle_hex_tokens(line);
            if hexes.len() == 2 {
                let Ok(cid) = u16::from_str_radix(&hexes[0], 16) else {
                    panic!("invalid bfchar CID: {}", hexes[0]);
                };
                map.insert(cid, decode_utf16be_hex(&hexes[1]));
            }
        } else if in_bfrange {
            let hexes = extract_angle_hex_tokens(line);
            if hexes.len() >= 3 {
                let Ok(start) = u16::from_str_radix(&hexes[0], 16) else {
                    panic!("invalid bfrange start: {}", hexes[0]);
                };
                let Ok(end) = u16::from_str_radix(&hexes[1], 16) else {
                    panic!("invalid bfrange end: {}", hexes[1]);
                };
                if line.contains('[') {
                    for (offset, dst) in hexes[2..].iter().enumerate() {
                        let Ok(off_u16) = u16::try_from(offset) else {
                            panic!("bfrange array offset {offset} exceeds u16::MAX");
                        };
                        let cid = start + off_u16;
                        if cid <= end {
                            map.insert(cid, decode_utf16be_hex(dst));
                        }
                    }
                } else {
                    let Ok(base) = u16::from_str_radix(&hexes[2], 16) else {
                        panic!("invalid bfrange base: {}", hexes[2]);
                    };
                    for cid in start..=end {
                        let code = base + (cid - start);
                        let Some(Ok(ch)) = char::decode_utf16([code]).next() else {
                            panic!("invalid UTF-16 unit 0x{code:04X} in bfrange");
                        };
                        map.insert(cid, ch.to_string());
                    }
                }
            }
        }
    }
    map
}

fn extract_angle_hex_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'>' {
                end += 1;
            }
            out.push(line[start..end].trim().to_owned());
            i = end + 1;
        } else {
            i += 1;
        }
    }
    out
}

pub fn tokenize_content_stream(bytes: &[u8]) -> Vec<StreamToken> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'%' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'(' {
            let (raw, next) = parse_literal_string(bytes, i);
            out.push(StreamToken::Str(raw));
            i = next;
            continue;
        }
        if bytes[i..].starts_with(b"<<") {
            out.push(StreamToken::DictStart);
            i += 2;
            continue;
        }
        if bytes[i..].starts_with(b">>") {
            out.push(StreamToken::DictEnd);
            i += 2;
            continue;
        }
        if b == b'<' {
            let (raw, next) = parse_hex_string(bytes, i);
            out.push(StreamToken::Str(raw));
            i = next;
            continue;
        }
        if b == b'[' {
            out.push(StreamToken::ArrayStart);
            i += 1;
            continue;
        }
        if b == b']' {
            out.push(StreamToken::ArrayEnd);
            i += 1;
            continue;
        }
        if b == b'/' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && !is_pdf_delimiter_or_ws(bytes[end]) {
                end += 1;
            }
            out.push(StreamToken::Name(
                String::from_utf8_lossy(&bytes[start..end]).into_owned(),
            ));
            i = end;
            continue;
        }

        let start = i;
        while i < bytes.len() && !is_pdf_delimiter_or_ws(bytes[i]) {
            i += 1;
        }
        let Ok(word) = std::str::from_utf8(&bytes[start..i]) else {
            panic!("non-UTF8 token in decompressed content stream");
        };
        if let Ok(num) = word.parse::<f32>() {
            out.push(StreamToken::Number(num));
        } else {
            out.push(StreamToken::Op(word.to_owned()));
        }
    }
    out
}

fn extract_actual_text_from_operands(operands: &[StreamToken]) -> Option<String> {
    for idx in 0..operands.len().saturating_sub(1) {
        if let (StreamToken::Name(name), StreamToken::Str(raw)) =
            (&operands[idx], &operands[idx + 1])
            && name == "ActualText"
        {
            return Some(decode_pdf_text_bytes(raw));
        }
    }
    None
}

fn decode_cid_string(
    raw: &[u8],
    cmap: &IndexMap<u16, String>,
    allow_notdef: bool,
    out: &mut String,
) {
    assert!(
        raw.len().is_multiple_of(2),
        "expected 2-byte Identity-H CIDs, got {} bytes",
        raw.len()
    );
    for &pair in raw.as_chunks::<2>().0 {
        let cid = u16::from_be_bytes(pair);
        if let Some(mapped) = cmap.get(&cid) {
            out.push_str(mapped);
        } else if allow_notdef && cid == 0 {
            out.push('\u{FFFD}');
        } else {
            panic!("missing ToUnicode CMap entry for CID 0x{cid:04X}");
        }
    }
}
