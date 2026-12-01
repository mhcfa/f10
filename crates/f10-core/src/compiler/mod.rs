//! Linear 4-pass document compiler pipeline (Pass 1–4 internals).

use std::fmt::Write as _;

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Consumed by S06 compile pipeline")
)]
pub(crate) mod bind;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Consumed by S06 compile pipeline")
)]
pub(crate) mod ingest;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Consumed by S06 compile pipeline and PDF emitter")
)]
pub(crate) mod layout;

/// Formats a map-indexed JSON AST path segment with deterministic escaping (e.g., `themes["light"]`).
pub(crate) fn format_map_key(parent: &str, key: &str) -> String {
    let mut out = String::with_capacity(parent.len() + key.len() + 4);
    out.push_str(parent);
    out.push_str("[\"");
    for ch in key.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push_str("\"]");
    out
}
