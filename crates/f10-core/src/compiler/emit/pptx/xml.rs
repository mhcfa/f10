//! Scoped, stack-checked XML 1.0 writer with strict character validation and deterministic escaping.

use crate::error::F10Error;

/// Returns `true` iff `ch` is a legal XML 1.0 (Fifth Edition §2.2) `Char`.
///
/// Rejects control characters outside `\t`, `\n`, `\r`, as well as `U+FFFE` and `U+FFFF`
/// (which `char::is_control()` does not flag).
pub(super) const fn is_xml_1_0_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x1_0000..=0x10_FFFF
    )
}

/// Deterministic, stack-checked UTF-8 XML 1.0 writer.
pub(super) struct XmlWriter {
    buf: String,
    stack: Vec<&'static str>,
}

impl XmlWriter {
    pub(super) fn new() -> Self {
        let mut buf = String::with_capacity(256);
        buf.push_str(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#);
        Self {
            buf,
            stack: Vec::new(),
        }
    }

    pub(super) fn empty(
        &mut self,
        tag: &'static str,
        attrs: &[(&str, &str)],
    ) -> Result<(), F10Error> {
        self.buf.push('<');
        self.buf.push_str(tag);
        write_attrs(&mut self.buf, attrs)?;
        self.buf.push_str("/>");
        Ok(())
    }

    pub(super) fn open(
        &mut self,
        tag: &'static str,
        attrs: &[(&str, &str)],
    ) -> Result<(), F10Error> {
        self.buf.push('<');
        self.buf.push_str(tag);
        write_attrs(&mut self.buf, attrs)?;
        self.buf.push('>');
        self.stack.push(tag);
        Ok(())
    }

    pub(super) fn close(&mut self, expected_tag: &'static str) -> Result<(), F10Error> {
        let Some(actual) = self.stack.pop() else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("XML stack underflow while closing `<{expected_tag}>`"),
            });
        };
        if actual != expected_tag {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "mismatched XML close tag: expected `</{expected_tag}>`, found open `<{actual}>`"
                ),
            });
        }
        self.buf.push_str("</");
        self.buf.push_str(expected_tag);
        self.buf.push('>');
        Ok(())
    }

    pub(super) fn elem<F>(
        &mut self,
        tag: &'static str,
        attrs: &[(&str, &str)],
        body: F,
    ) -> Result<(), F10Error>
    where
        F: FnOnce(&mut Self) -> Result<(), F10Error>,
    {
        self.open(tag, attrs)?;
        body(self)?;
        self.close(tag)
    }

    pub(super) fn text_elem(
        &mut self,
        tag: &'static str,
        attrs: &[(&str, &str)],
        text: &str,
    ) -> Result<(), F10Error> {
        self.open(tag, attrs)?;
        write_escaped_text(&mut self.buf, text)?;
        self.close(tag)
    }

    pub(super) fn finish(self) -> Result<Vec<u8>, F10Error> {
        if !self.stack.is_empty() {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "unclosed XML element(s) at document end: {}",
                    self.stack.join(" > ")
                ),
            });
        }
        Ok(self.buf.into_bytes())
    }
}

fn write_attrs(buf: &mut String, attrs: &[(&str, &str)]) -> Result<(), F10Error> {
    for &(key, value) in attrs {
        buf.push(' ');
        buf.push_str(key);
        buf.push_str("=\"");
        write_escaped_attr(buf, value)?;
        buf.push('"');
    }
    Ok(())
}

fn write_escaped_text(buf: &mut String, text: &str) -> Result<(), F10Error> {
    for ch in text.chars() {
        if !is_xml_1_0_char(ch) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!("illegal XML 1.0 character U+{:04X} in text", u32::from(ch)),
            });
        }
        match ch {
            '&' => buf.push_str("&amp;"),
            '<' => buf.push_str("&lt;"),
            '>' => buf.push_str("&gt;"),
            '\r' => buf.push_str("&#xD;"),
            _ => buf.push(ch),
        }
    }
    Ok(())
}

fn write_escaped_attr(buf: &mut String, value: &str) -> Result<(), F10Error> {
    for ch in value.chars() {
        if !is_xml_1_0_char(ch) {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "illegal XML 1.0 character U+{:04X} in attribute value",
                    u32::from(ch)
                ),
            });
        }
        match ch {
            '&' => buf.push_str("&amp;"),
            '<' => buf.push_str("&lt;"),
            '>' => buf.push_str("&gt;"),
            '"' => buf.push_str("&quot;"),
            '\'' => buf.push_str("&apos;"),
            '\t' => buf.push_str("&#x9;"),
            '\n' => buf.push_str("&#xA;"),
            '\r' => buf.push_str("&#xD;"),
            _ => buf.push(ch),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::compiler::emit::pptx::xml::{XmlWriter, is_xml_1_0_char};
    use crate::error::ErrorCode;

    #[test]
    fn xml_1_0_char_predicate_matches_spec_boundaries() {
        assert!(is_xml_1_0_char('\t'));
        assert!(is_xml_1_0_char('\n'));
        assert!(is_xml_1_0_char('\r'));
        assert!(is_xml_1_0_char(' '));
        assert!(is_xml_1_0_char('\u{D7FF}'));
        assert!(is_xml_1_0_char('\u{E000}'));
        assert!(is_xml_1_0_char('\u{FFFD}'));
        assert!(is_xml_1_0_char('\u{10000}'));
        assert!(is_xml_1_0_char('\u{10FFFF}'));

        for bad in [
            '\u{0000}', '\u{0008}', '\u{000B}', '\u{000C}', '\u{001F}', '\u{FFFE}', '\u{FFFF}',
        ] {
            assert!(
                !is_xml_1_0_char(bad),
                "expected U+{:04X} illegal",
                bad as u32
            );
        }
    }

    #[test]
    fn xml_writer_escapes_special_chars_and_omits_xml_space_preserve_on_at() {
        let mut w = XmlWriter::new();
        w.elem(
            "root",
            &[("url", "https://ex.com/?a=1&b=\"2\"&c='3'<4>")],
            |w| w.text_elem("a:t", &[], "  A & B < C > \"D\" 'E'  "),
        )
        .unwrap();
        let xml = String::from_utf8(w.finish().unwrap()).unwrap();
        assert!(xml.contains(
            r#"url="https://ex.com/?a=1&amp;b=&quot;2&quot;&amp;c=&apos;3&apos;&lt;4&gt;""#
        ));
        assert!(xml.contains("<a:t>  A &amp; B &lt; C &gt; \"D\" 'E'  </a:t>"));
        assert!(!xml.contains("xml:space"));
    }

    #[test]
    fn xml_writer_rejects_illegal_chars_and_stack_errors() {
        for bad in ["\u{0000}", "\u{000B}", "\u{FFFE}", "\u{FFFF}"] {
            let mut w = XmlWriter::new();
            let err = w.text_elem("a:t", &[], bad).unwrap_err();
            assert_eq!(err.code(), ErrorCode::PptxEmitFailed);

            let mut w2 = XmlWriter::new();
            let err2 = w2.empty("a:t", &[("val", bad)]).unwrap_err();
            assert_eq!(err2.code(), ErrorCode::PptxEmitFailed);
        }

        // Unclosed element fails finish().
        let mut unclosed = XmlWriter::new();
        unclosed.open("p:sld", &[]).unwrap();
        let err = unclosed.finish().unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert!(err.to_string().contains("unclosed"));

        // Mismatched close fails immediately.
        let mut mismatch = XmlWriter::new();
        mismatch.open("p:sld", &[]).unwrap();
        let err = mismatch.close("p:cSld").unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert!(err.to_string().contains("mismatched"));

        // Underflow close fails immediately.
        let mut underflow = XmlWriter::new();
        let err = underflow.close("p:sld").unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
        assert!(err.to_string().contains("underflow"));
    }
}
