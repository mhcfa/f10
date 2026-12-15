//! Layer 2 shared DrawingML rich-text paragraph, run, line-break, and hyperlink writer.

use crate::compiler::bind::{BoundDocument, BoundRunStyle, BoundTextRun};
use crate::compiler::emit::pptx::context::{RegisteredLink, SlideContext, ValidatedFontMap};
use crate::compiler::emit::pptx::style::{
    ResolvedRunFonts, resolve_fallback_fonts, resolve_run_fonts, write_solid_fill,
};
use crate::compiler::emit::pptx::units::{HundredthsPt, ThousandthsPct};
use crate::compiler::emit::pptx::xml::XmlWriter;
use crate::compiler::ingest::ValidatedLinkTarget;
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::Pt;
use crate::spec::{Rgba, TextAlign};
use crate::text::{
    PhysicalTextAlign, SUPERSCRIPT_BASELINE_SHIFT_RATIO, ShapedParagraph, resolve_physical_align,
};

const HLINK_COLOR_EXT_URI: &str = "{A12FA001-AC4F-418D-AE19-62706E023703}";
const XMLNS_AHYP: &str = "http://schemas.microsoft.com/office/drawing/2018/hyperlinkcolor";
const INTERNAL_SLIDE_JUMP_ACTION: &str = "ppaction://hlinksldjump";

/// Controls how embedded `\n` characters inside `BoundTextRun`s are lowered to DrawingML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NewlineMode {
    /// Splits `\n` into separate `<a:p>` paragraphs (`BoundText`, merged `box -> text`, tables).
    SplitParagraphs,
    /// Emits `<a:br><a:rPr .../></a:br>` inside a single `<a:p>` (`BoundList` items).
    LineBreak,
}

/// Shared immutable/mutable context for emitting DrawingML text runs and hyperlinks on a slide.
pub(super) struct RichTextContext<'a, 's> {
    pub doc: &'a BoundDocument,
    pub fonts: &'a FontSet,
    pub font_map: &'a ValidatedFontMap,
    pub slide_ctx: &'s mut SlideContext,
    pub inherited_opacity: f64,
}

/// Borrowed paragraph inputs shared by standalone text, merged `box -> text`, and lists.
pub(super) struct RichTextSpec<'a> {
    pub runs: &'a [BoundTextRun],
    pub links: &'a [ValidatedLinkTarget],
    pub base_style: BoundRunStyle,
    pub leading: Pt,
    pub align: TextAlign,
    pub paragraph: &'a ShapedParagraph,
}

/// Optional styled prefix run prepended inside the first `<a:p>` (used for hanging-indent list markers).
pub(super) struct PrefixRun<'a> {
    pub text: &'a str,
    pub style: BoundRunStyle,
    pub marker_paragraph: &'a ShapedParagraph,
}

/// Single-style character properties for a `ChartText` run emitted inside a chart `<p:grpSp>`.
#[derive(Debug, Clone, Copy)]
pub(super) struct ChartTextRunStyle<'a> {
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    pub color: Rgba,
    pub fonts: ResolvedRunFonts<'a>,
}

/// Writes `<p:txBody>` for a single-style `ChartText` shape (`wrap="none"`, zero insets,
/// `anchor="ctr"`, `<a:noAutofit/>`, omitted `<a:lnSpc>`, `spcBef=0`, `spcAft=0`,
/// `<a:br/>` for synthetic `\n`, and explicit `<a:endParaRPr>`).
pub(super) fn write_chart_text_body(
    w: &mut XmlWriter,
    content: &str,
    algn: &'static str,
    is_rtl: bool,
    style: ChartTextRunStyle<'_>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    let ppr_attrs: &[(&str, &str)] = if is_rtl {
        &[("algn", algn), ("rtl", "1")]
    } else {
        &[("algn", algn)]
    };
    let rpr = RprSpec {
        size: style.size,
        weight: style.weight,
        italic: style.italic,
        underline: false,
        superscript: false,
        letter_spacing: Pt::ZERO,
        color: style.color,
        fonts: style.fonts,
    };

    w.elem("p:txBody", &[], |w| {
        w.elem(
            "a:bodyPr",
            &[
                ("wrap", "none"),
                ("lIns", "0"),
                ("tIns", "0"),
                ("rIns", "0"),
                ("bIns", "0"),
                ("anchor", "ctr"),
            ],
            |w| w.empty("a:noAutofit", &[]),
        )?;
        w.empty("a:lstStyle", &[])?;
        w.elem("a:p", &[], |w| {
            w.elem("a:pPr", ppr_attrs, |w| {
                w.elem("a:spcBef", &[], |w| w.empty("a:spcPts", &[("val", "0")]))?;
                w.elem("a:spcAft", &[], |w| w.empty("a:spcPts", &[("val", "0")]))
            })?;
            let mut parts = content.split('\n');
            if let Some(first) = parts.next()
                && !first.is_empty()
            {
                w.elem("a:r", &[], |w| {
                    write_rpr_spec(w, "a:rPr", rpr, None, inherited_opacity)?;
                    w.text_elem("a:t", &[], first)
                })?;
            }
            for part in parts {
                w.elem("a:br", &[], |w| {
                    write_rpr_spec(w, "a:rPr", rpr, None, inherited_opacity)
                })?;
                if !part.is_empty() {
                    w.elem("a:r", &[], |w| {
                        write_rpr_spec(w, "a:rPr", rpr, None, inherited_opacity)?;
                        w.text_elem("a:t", &[], part)
                    })?;
                }
            }
            write_rpr_spec(w, "a:endParaRPr", rpr, None, inherited_opacity)
        })
    })
}

/// Maps logical `TextAlign` + RTL direction to OOXML `<a:pPr algn="l|ctr|r">`.
pub(super) const fn physical_algn_attr(align: TextAlign, is_rtl: bool) -> &'static str {
    match resolve_physical_align(align, is_rtl) {
        PhysicalTextAlign::Left => "l",
        PhysicalTextAlign::Center => "ctr",
        PhysicalTextAlign::Right => "r",
    }
}

struct RunSegment<'a> {
    text: &'a str,
    style: BoundRunStyle,
    link_index: Option<usize>,
    run_index: u32,
}

/// Writes `<a:p>` elements using standard text `<a:pPr>` (`algn`, `rtl`, `lnSpc`, `spcBef=0`, `spcAft=0`).
pub(super) fn write_text_paragraphs(
    w: &mut XmlWriter,
    ctx: &mut RichTextContext<'_, '_>,
    spec: &RichTextSpec<'_>,
) -> Result<(), F10Error> {
    let algn = physical_algn_attr(spec.align, spec.paragraph.is_rtl);
    let leading_val = HundredthsPt::from_spacing_pt(spec.leading.get())?.to_string();
    write_paragraphs_with_ppr(w, ctx, spec, NewlineMode::SplitParagraphs, None, |w| {
        write_standard_ppr(w, algn, spec.paragraph.is_rtl, &leading_val)
    })
}

/// Writes `<a:p>` elements for `spec` with caller-supplied `<a:pPr>` and optional leading prefix run.
///
/// Under `NewlineMode::SplitParagraphs`, `\n` splits into separate `<a:p>` elements (each with
/// explicit `<a:endParaRPr>` including blanks). Under `NewlineMode::LineBreak`, emits a single
/// `<a:p>` using `<a:br><a:rPr .../></a:br>` for embedded `\n`.
pub(super) fn write_paragraphs_with_ppr<F>(
    w: &mut XmlWriter,
    ctx: &mut RichTextContext<'_, '_>,
    spec: &RichTextSpec<'_>,
    newline_mode: NewlineMode,
    prefix: Option<PrefixRun<'_>>,
    mut write_ppr: F,
) -> Result<(), F10Error>
where
    F: FnMut(&mut XmlWriter) -> Result<(), F10Error>,
{
    match newline_mode {
        NewlineMode::SplitParagraphs => {
            let split = split_runs_into_paragraphs(spec.runs)?;
            let mut prefix_opt = prefix;
            for segments in split {
                w.elem("a:p", &[], |w| {
                    write_ppr(w)?;
                    if let Some(pref) = prefix_opt.take() {
                        write_prefix_run(w, ctx, pref)?;
                    }
                    for seg in &segments {
                        write_run_segment(w, ctx, spec, seg)?;
                    }
                    write_end_para_rpr(w, ctx, spec.base_style)
                })?;
            }
            Ok(())
        }
        NewlineMode::LineBreak => w.elem("a:p", &[], |w| {
            write_ppr(w)?;
            if let Some(pref) = prefix {
                write_prefix_run(w, ctx, pref)?;
            }
            for (idx, run) in spec.runs.iter().enumerate() {
                let run_index = u32::try_from(idx).map_err(|_| F10Error::PptxEmitFailed {
                    reason: format!("text run index {idx} exceeds u32"),
                })?;
                let fonts = resolve_run_fonts(
                    ctx.doc,
                    ctx.fonts,
                    ctx.font_map,
                    spec.paragraph,
                    run_index,
                    run.style.font_stack,
                )?;
                let link = if run.text.bytes().any(|b| b != b'\n') {
                    resolve_optional_link(ctx, spec.links, run.link_index)?
                } else {
                    None
                };

                let mut parts = run.text.split('\n');
                if let Some(first) = parts.next()
                    && !first.is_empty()
                {
                    write_run_with_fonts(
                        w,
                        first,
                        run.style,
                        fonts,
                        link.as_ref(),
                        ctx.inherited_opacity,
                    )?;
                }
                for part in parts {
                    w.elem("a:br", &[], |w| {
                        write_rpr(w, "a:rPr", run.style, fonts, None, ctx.inherited_opacity)
                    })?;
                    if !part.is_empty() {
                        write_run_with_fonts(
                            w,
                            part,
                            run.style,
                            fonts,
                            link.as_ref(),
                            ctx.inherited_opacity,
                        )?;
                    }
                }
            }
            write_end_para_rpr(w, ctx, spec.base_style)
        }),
    }
}

fn write_prefix_run(
    w: &mut XmlWriter,
    ctx: &RichTextContext<'_, '_>,
    prefix: PrefixRun<'_>,
) -> Result<(), F10Error> {
    let fonts = resolve_run_fonts(
        ctx.doc,
        ctx.fonts,
        ctx.font_map,
        prefix.marker_paragraph,
        0,
        prefix.style.font_stack,
    )?;
    write_run_with_fonts(
        w,
        prefix.text,
        prefix.style,
        fonts,
        None,
        ctx.inherited_opacity,
    )
}

fn write_standard_ppr(
    w: &mut XmlWriter,
    algn: &str,
    is_rtl: bool,
    leading_val: &str,
) -> Result<(), F10Error> {
    let attrs: &[(&str, &str)] = if is_rtl {
        &[("algn", algn), ("rtl", "1")]
    } else {
        &[("algn", algn)]
    };
    w.elem("a:pPr", attrs, |w| {
        w.elem("a:lnSpc", &[], |w| {
            w.empty("a:spcPts", &[("val", leading_val)])
        })?;
        w.elem("a:spcBef", &[], |w| w.empty("a:spcPts", &[("val", "0")]))?;
        w.elem("a:spcAft", &[], |w| w.empty("a:spcPts", &[("val", "0")]))
    })
}

fn split_runs_into_paragraphs<'a>(
    runs: &'a [BoundTextRun],
) -> Result<Vec<Vec<RunSegment<'a>>>, F10Error> {
    let mut paragraphs: Vec<Vec<RunSegment<'a>>> = vec![Vec::new()];
    for (idx, run) in runs.iter().enumerate() {
        let run_index = u32::try_from(idx).map_err(|_| F10Error::PptxEmitFailed {
            reason: format!("text run index {idx} exceeds u32"),
        })?;
        let mut parts = run.text.split('\n');
        if let Some(first) = parts.next()
            && !first.is_empty()
            && let Some(current) = paragraphs.last_mut()
        {
            current.push(RunSegment {
                text: first,
                style: run.style,
                link_index: run.link_index,
                run_index,
            });
        }
        for part in parts {
            let mut next_para = Vec::new();
            if !part.is_empty() {
                next_para.push(RunSegment {
                    text: part,
                    style: run.style,
                    link_index: run.link_index,
                    run_index,
                });
            }
            paragraphs.push(next_para);
        }
    }
    Ok(paragraphs)
}

fn write_run_segment(
    w: &mut XmlWriter,
    ctx: &mut RichTextContext<'_, '_>,
    spec: &RichTextSpec<'_>,
    seg: &RunSegment<'_>,
) -> Result<(), F10Error> {
    let fonts = resolve_run_fonts(
        ctx.doc,
        ctx.fonts,
        ctx.font_map,
        spec.paragraph,
        seg.run_index,
        seg.style.font_stack,
    )?;
    let link = resolve_optional_link(ctx, spec.links, seg.link_index)?;
    write_run_with_fonts(
        w,
        seg.text,
        seg.style,
        fonts,
        link.as_ref(),
        ctx.inherited_opacity,
    )
}

fn resolve_optional_link(
    ctx: &mut RichTextContext<'_, '_>,
    links: &[ValidatedLinkTarget],
    link_index: Option<usize>,
) -> Result<Option<RegisteredLink>, F10Error> {
    let Some(idx) = link_index else {
        return Ok(None);
    };
    let Some(target) = links.get(idx) else {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "link index {idx} out of bounds for {} bound links",
                links.len()
            ),
        });
    };
    ctx.slide_ctx.register_link(ctx.doc, target).map(Some)
}

fn write_run_with_fonts(
    w: &mut XmlWriter,
    text: &str,
    style: BoundRunStyle,
    fonts: ResolvedRunFonts<'_>,
    link: Option<&RegisteredLink>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    w.elem("a:r", &[], |w| {
        write_rpr(w, "a:rPr", style, fonts, link, inherited_opacity)?;
        w.text_elem("a:t", &[], text)
    })
}

fn write_end_para_rpr(
    w: &mut XmlWriter,
    ctx: &RichTextContext<'_, '_>,
    base_style: BoundRunStyle,
) -> Result<(), F10Error> {
    let fonts = resolve_fallback_fonts(ctx.doc, ctx.font_map, base_style.font_stack)?;
    write_rpr(
        w,
        "a:endParaRPr",
        base_style,
        fonts,
        None,
        ctx.inherited_opacity,
    )
}

#[derive(Clone, Copy)]
struct RprSpec<'a> {
    size: Pt,
    weight: u16,
    italic: bool,
    underline: bool,
    superscript: bool,
    letter_spacing: Pt,
    color: Rgba,
    fonts: ResolvedRunFonts<'a>,
}

fn write_rpr(
    w: &mut XmlWriter,
    tag: &'static str,
    style: BoundRunStyle,
    fonts: ResolvedRunFonts<'_>,
    link: Option<&RegisteredLink>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    write_rpr_spec(
        w,
        tag,
        RprSpec {
            size: style.size,
            weight: style.weight,
            italic: style.italic,
            underline: style.underline,
            superscript: style.superscript,
            letter_spacing: style.letter_spacing,
            color: style.color,
            fonts,
        },
        link,
        inherited_opacity,
    )
}

fn write_rpr_spec(
    w: &mut XmlWriter,
    tag: &'static str,
    style: RprSpec<'_>,
    link: Option<&RegisteredLink>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    let sz_str = HundredthsPt::from_font_size_pt(style.size.get())?.to_string();
    let bold_str = if style.weight >= 600 { "1" } else { "0" };
    let italic_str = if style.italic { "1" } else { "0" };
    let spc = HundredthsPt::from_letter_spacing_pt(style.letter_spacing.get())?;
    let spc_str = spc.to_string();
    let baseline_str = if style.superscript {
        Some(
            ThousandthsPct::from_signed_ratio(f64::from(SUPERSCRIPT_BASELINE_SHIFT_RATIO))?
                .to_string(),
        )
    } else {
        None
    };

    let mut attrs: Vec<(&str, &str)> = Vec::with_capacity(7);
    attrs.push(("lang", "en-US"));
    attrs.push(("sz", sz_str.as_str()));
    attrs.push(("b", bold_str));
    attrs.push(("i", italic_str));
    if style.underline {
        attrs.push(("u", "sng"));
    }
    if let Some(baseline) = baseline_str.as_deref() {
        attrs.push(("baseline", baseline));
    }
    if spc.get() != 0 {
        attrs.push(("spc", spc_str.as_str()));
    }

    // Strict ECMA-376 CT_TextCharacterProperties child sequence:
    // solidFill -> latin -> ea -> cs -> hlinkClick.
    w.elem(tag, &attrs, |w| {
        write_solid_fill(w, style.color, inherited_opacity)?;
        w.empty("a:latin", &[("typeface", style.fonts.latin)])?;
        w.empty("a:ea", &[("typeface", style.fonts.ea)])?;
        w.empty("a:cs", &[("typeface", style.fonts.cs)])?;
        if let Some(reg_link) = link {
            write_hlink_click(w, reg_link)?;
        }
        Ok(())
    })
}

fn write_hlink_click(w: &mut XmlWriter, link: &RegisteredLink) -> Result<(), F10Error> {
    let attrs: &[(&str, &str)] = if link.is_internal {
        &[
            ("r:id", link.rel_id.as_str()),
            ("action", INTERNAL_SLIDE_JUMP_ACTION),
        ]
    } else {
        &[("r:id", link.rel_id.as_str())]
    };
    w.elem("a:hlinkClick", attrs, |w| {
        w.elem("a:extLst", &[], |w| {
            w.elem("a:ext", &[("uri", HLINK_COLOR_EXT_URI)], |w| {
                w.empty(
                    "ahyp:hlinkClr",
                    &[("xmlns:ahyp", XMLNS_AHYP), ("val", "tx")],
                )
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use crate::compiler::emit::pptx::style::ResolvedRunFonts;
    use crate::compiler::emit::pptx::text::{
        ChartTextRunStyle, physical_algn_attr, write_chart_text_body,
    };
    use crate::compiler::emit::pptx::xml::XmlWriter;
    use crate::error::ErrorCode;
    use crate::geometry::Pt;
    use crate::spec::{Rgba, TextAlign};

    #[test]
    fn physical_algn_attr_resolves_ltr_and_rtl() {
        assert_eq!(physical_algn_attr(TextAlign::Start, false), "l");
        assert_eq!(physical_algn_attr(TextAlign::Center, false), "ctr");
        assert_eq!(physical_algn_attr(TextAlign::End, false), "r");
        assert_eq!(physical_algn_attr(TextAlign::Start, true), "r");
        assert_eq!(physical_algn_attr(TextAlign::Center, true), "ctr");
        assert_eq!(physical_algn_attr(TextAlign::End, true), "l");
    }

    #[test]
    fn write_chart_text_body_emits_style_breaks_rtl_opacity_and_rejects_bad_xml_char() {
        let render = |content: &str,
                      algn: &'static str,
                      is_rtl: bool,
                      weight: u16,
                      italic: bool,
                      opacity: f64| {
            let mut w = XmlWriter::new();
            let style = ChartTextRunStyle {
                size: Pt::new("sz", 9.5).unwrap(),
                weight,
                italic,
                color: Rgba {
                    r: 0x11,
                    g: 0x22,
                    b: 0x33,
                    a: 255,
                },
                fonts: ResolvedRunFonts {
                    latin: "Calibri",
                    ea: "Microsoft YaHei",
                    cs: "Tahoma",
                },
            };
            let res = write_chart_text_body(&mut w, content, algn, is_rtl, style, opacity);
            res.map(|()| String::from_utf8(w.finish().unwrap()).unwrap())
        };

        // Bold threshold (600 -> b="1"), italic, RTL, opacity 0.5, synthetic newline -> `<a:br>`, no `<a:lnSpc>`.
        let xml = render("Line 1\nLine 2", "ctr", true, 600, true, 0.5).unwrap();
        assert!(xml.contains(
            r#"<a:bodyPr wrap="none" lIns="0" tIns="0" rIns="0" bIns="0" anchor="ctr"><a:noAutofit/></a:bodyPr>"#
        ));
        assert!(xml.contains("<a:lstStyle/>"));
        assert!(xml.contains(r#"<a:pPr algn="ctr" rtl="1"><a:spcBef><a:spcPts val="0"/></a:spcBef><a:spcAft><a:spcPts val="0"/></a:spcAft></a:pPr>"#));
        assert!(!xml.contains("a:lnSpc"));
        assert!(xml.contains(r#"<a:rPr lang="en-US" sz="950" b="1" i="1">"#));
        assert!(xml.contains(r#"<a:srgbClr val="112233"><a:alpha val="50000"/></a:srgbClr>"#));
        assert!(xml.contains(r#"<a:latin typeface="Calibri"/><a:ea typeface="Microsoft YaHei"/><a:cs typeface="Tahoma"/>"#));
        assert!(xml.contains("<a:t>Line 1</a:t>"));
        assert!(xml.contains("<a:br><a:rPr "));
        assert!(xml.contains("<a:t>Line 2</a:t>"));
        assert!(xml.contains(r#"<a:endParaRPr lang="en-US" sz="950" b="1" i="1">"#));

        // Weight 599 -> b="0", LTR omits `rtl="1"`.
        let xml_reg = render("Regular", "r", false, 599, false, 1.0).unwrap();
        assert!(xml_reg.contains(r#"<a:pPr algn="r">"#));
        assert!(!xml_reg.contains(r#"rtl="1""#));
        assert!(xml_reg.contains(r#"<a:rPr lang="en-US" sz="950" b="0" i="0">"#));
        assert!(!xml_reg.contains("a:alpha"));

        // Illegal XML 1.0 char fails fast with `PptxEmitFailed`.
        let err = render("Bad\u{000B}Text", "l", false, 400, false, 1.0).unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
    }
}
