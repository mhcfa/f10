//! Linear 4-pass document compiler pipeline (Pass 1–4 internals).

#[cfg_attr(not(test), expect(dead_code, reason = "Consumed by S03 bind pass"))]
pub(crate) mod ingest;
