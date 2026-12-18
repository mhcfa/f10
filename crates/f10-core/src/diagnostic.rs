//! Structured Pass 3 layout, glyph, and chart diagnostics.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::id::NodeId;

/// Diagnostic severity level (`Error` blocks `emit_pdf()`; `Warning` is advisory).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    /// Returns the canonical lowercase wire string for this diagnostic severity.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

/// Stable machine-readable diagnostic code emitted during Pass 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DiagnosticCode {
    Overflow,
    UnboundedSize,
    GridCollision,
    GridOutOfBounds,
    MissingGlyph,
    ChartTooSmall,
    ChartLabelCollision,
    ConnectorCollision,
}

impl DiagnosticCode {
    /// Returns the canonical `SCREAMING_SNAKE_CASE` wire string for this diagnostic code.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Overflow => "OVERFLOW",
            Self::UnboundedSize => "UNBOUNDED_SIZE",
            Self::GridCollision => "GRID_COLLISION",
            Self::GridOutOfBounds => "GRID_OUT_OF_BOUNDS",
            Self::MissingGlyph => "MISSING_GLYPH",
            Self::ChartTooSmall => "CHART_TOO_SMALL",
            Self::ChartLabelCollision => "CHART_LABEL_COLLISION",
            Self::ConnectorCollision => "CONNECTOR_COLLISION",
        }
    }
}

/// Structured Pass 3 diagnostic using 1-based physical page numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<NonZeroU32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<NodeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ast_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ancestor_label: Option<String>,
    pub message: String,
}

impl Diagnostic {
    /// Returns `true` if this diagnostic is a hard `Error`.
    pub fn is_error(&self) -> bool {
        match self.severity {
            Severity::Error => true,
            Severity::Warning => false,
        }
    }
}

/// Sorts deterministically by:
/// `(page, severity, ast_path, node_id, code, page_id, label, ancestor_label, message)`.
pub fn sort_diagnostics(diagnostics: &mut [Diagnostic]) {
    diagnostics.sort_by(|left, right| {
        (
            left.page,
            left.severity,
            left.ast_path.as_deref(),
            left.node_id,
            left.code,
            left.page_id.as_deref(),
            left.label.as_deref(),
            left.ancestor_label.as_deref(),
            left.message.as_str(),
        )
            .cmp(&(
                right.page,
                right.severity,
                right.ast_path.as_deref(),
                right.node_id,
                right.code,
                right.page_id.as_deref(),
                right.label.as_deref(),
                right.ancestor_label.as_deref(),
                right.message.as_str(),
            ))
    });
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use serde_json::json;

    use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
    use crate::id::NodeId;

    fn diag(code: DiagnosticCode, severity: Severity, message: &str) -> Diagnostic {
        Diagnostic {
            code,
            severity,
            page: None,
            page_id: None,
            node_id: None,
            ast_path: None,
            label: None,
            ancestor_label: None,
            message: message.to_owned(),
        }
    }

    fn page_diag(
        code: DiagnosticCode,
        severity: Severity,
        page: u32,
        page_id: &str,
        node_id: u32,
        ast_path: &str,
        label: Option<&str>,
    ) -> Diagnostic {
        Diagnostic {
            code,
            severity,
            page: Some(NonZeroU32::new(page).unwrap()),
            page_id: Some(page_id.to_owned()),
            node_id: Some(NodeId::new(node_id)),
            ast_path: Some(ast_path.to_owned()),
            label: label.map(str::to_owned),
            ancestor_label: None,
            message: "m1".to_owned(),
        }
    }

    #[test]
    fn diagnostic_json_schema_skips_none_fields_and_formats_enums() {
        let minimal = diag(
            DiagnosticCode::MissingGlyph,
            Severity::Warning,
            "missing U+4E2D",
        );
        assert!(!minimal.is_error());
        assert_eq!(
            serde_json::to_value(&minimal).unwrap(),
            json!({
                "code": "MISSING_GLYPH",
                "severity": "warning",
                "message": "missing U+4E2D"
            })
        );
        assert_eq!(
            serde_json::from_value::<Diagnostic>(serde_json::to_value(&minimal).unwrap()).unwrap(),
            minimal
        );

        let mut full = page_diag(
            DiagnosticCode::GridOutOfBounds,
            Severity::Error,
            2,
            "exec-summary",
            14,
            "pages[1].root.children[0]",
            Some("hero-grid"),
        );
        full.message = "grid item out of bounds".to_owned();
        assert!(full.is_error());
        assert_eq!(
            serde_json::to_value(&full).unwrap(),
            json!({
                "code": "GRID_OUT_OF_BOUNDS",
                "severity": "error",
                "page": 2,
                "pageId": "exec-summary",
                "nodeId": 14,
                "astPath": "pages[1].root.children[0]",
                "label": "hero-grid",
                "message": "grid item out of bounds"
            })
        );
        assert_eq!(
            serde_json::from_value::<Diagnostic>(serde_json::to_value(&full).unwrap()).unwrap(),
            full
        );

        let all_codes = [
            (DiagnosticCode::Overflow, "OVERFLOW"),
            (DiagnosticCode::UnboundedSize, "UNBOUNDED_SIZE"),
            (DiagnosticCode::GridCollision, "GRID_COLLISION"),
            (DiagnosticCode::GridOutOfBounds, "GRID_OUT_OF_BOUNDS"),
            (DiagnosticCode::MissingGlyph, "MISSING_GLYPH"),
            (DiagnosticCode::ChartTooSmall, "CHART_TOO_SMALL"),
            (DiagnosticCode::ChartLabelCollision, "CHART_LABEL_COLLISION"),
            (DiagnosticCode::ConnectorCollision, "CONNECTOR_COLLISION"),
        ];
        for (code, expected) in all_codes {
            assert_eq!(serde_json::to_value(code).unwrap(), json!(expected));
        }

        // Page 0 is unrepresentable via NonZeroU32.
        let zero_page = json!({
            "code": "OVERFLOW",
            "severity": "error",
            "page": 0,
            "message": "invalid page"
        });
        assert!(serde_json::from_value::<Diagnostic>(zero_page).is_err());

        // `ancestorLabel` omitted when None, serialized and round-tripped when Some.
        let mut with_ancestor = page_diag(
            DiagnosticCode::Overflow,
            Severity::Error,
            1,
            "p1",
            4,
            "pages[0].root.child",
            None,
        );
        with_ancestor.ancestor_label = Some("exec-risks-mod".to_owned());
        let with_ancestor_json = serde_json::to_value(&with_ancestor).unwrap();
        assert_eq!(
            with_ancestor_json,
            json!({
                "code": "OVERFLOW",
                "severity": "error",
                "page": 1,
                "pageId": "p1",
                "nodeId": 4,
                "astPath": "pages[0].root.child",
                "ancestorLabel": "exec-risks-mod",
                "message": "m1"
            })
        );
        assert!(with_ancestor_json.get("label").is_none());
        assert_eq!(
            serde_json::from_value::<Diagnostic>(with_ancestor_json).unwrap(),
            with_ancestor
        );
    }

    #[test]
    fn sort_diagnostics_breaks_ties_on_ancestor_label_after_label() {
        let mut label_a_anc_z = page_diag(
            DiagnosticCode::Overflow,
            Severity::Error,
            1,
            "p1",
            2,
            "pages[0].b",
            Some("a"),
        );
        label_a_anc_z.ancestor_label = Some("z".to_owned());
        label_a_anc_z.message = "m9".to_owned();

        let mut label_b_anc_none = page_diag(
            DiagnosticCode::Overflow,
            Severity::Error,
            1,
            "p1",
            2,
            "pages[0].b",
            Some("b"),
        );
        label_b_anc_none.message = "m9".to_owned();

        let mut label_b_anc_a_msg2 = page_diag(
            DiagnosticCode::Overflow,
            Severity::Error,
            1,
            "p1",
            2,
            "pages[0].b",
            Some("b"),
        );
        label_b_anc_a_msg2.ancestor_label = Some("a".to_owned());
        label_b_anc_a_msg2.message = "m2".to_owned();

        let mut label_b_anc_b_msg1 = page_diag(
            DiagnosticCode::Overflow,
            Severity::Error,
            1,
            "p1",
            2,
            "pages[0].b",
            Some("b"),
        );
        label_b_anc_b_msg1.ancestor_label = Some("b".to_owned());
        label_b_anc_b_msg1.message = "m1".to_owned();

        let mut label_b_anc_b_msg2 = label_b_anc_b_msg1.clone();
        label_b_anc_b_msg2.message = "m2".to_owned();

        let expected = vec![
            // label ("a" < "b") beats ancestor_label ("z" > None)
            label_a_anc_z,
            // ancestor_label (None < Some("a")) beats message ("m9" > "m2")
            label_b_anc_none,
            // ancestor_label ("a" < "b") beats message ("m2" > "m1")
            label_b_anc_a_msg2,
            // message ("m1" < "m2") breaks ties when ancestor_label matches
            label_b_anc_b_msg1,
            label_b_anc_b_msg2,
        ];

        let mut reversed = expected.clone();
        reversed.reverse();
        sort_diagnostics(&mut reversed);
        assert_eq!(reversed, expected);
    }

    #[test]
    fn sort_diagnostics_enforces_exact_total_tuple_order() {
        let mut label_a_msg2 = page_diag(
            DiagnosticCode::Overflow,
            Severity::Error,
            1,
            "p1",
            2,
            "pages[0].b",
            Some("a"),
        );
        label_a_msg2.message = "m2".to_owned();

        let mut label_b_msg2 = page_diag(
            DiagnosticCode::Overflow,
            Severity::Error,
            1,
            "p1",
            2,
            "pages[0].b",
            Some("b"),
        );
        label_b_msg2.message = "m2".to_owned();

        let mut warn = page_diag(
            DiagnosticCode::ChartLabelCollision,
            Severity::Warning,
            1,
            "p1",
            0,
            "pages[0].a",
            None,
        );
        warn.message = "warn".to_owned();

        let mut p2_err = page_diag(
            DiagnosticCode::GridCollision,
            Severity::Error,
            2,
            "p2",
            0,
            "pages[1].a",
            None,
        );
        p2_err.message = "p2 err".to_owned();

        let expected = vec![
            // Document-level (page: None) first, Error before Warning (page > severity via [1] vs [2])
            diag(DiagnosticCode::Overflow, Severity::Error, "doc error"),
            diag(
                DiagnosticCode::MissingGlyph,
                Severity::Warning,
                "doc warning",
            ),
            // Page 1, Error: falsifies every adjacent tie-break precedence pair:
            // [2] vs [3]: ast_path ("a" < "b") beats node_id (2 > 1)
            page_diag(
                DiagnosticCode::UnboundedSize,
                Severity::Error,
                1,
                "p1",
                2,
                "pages[0].a",
                Some("lbl"),
            ),
            // [3] vs [4]: node_id (1 < 2) beats code (ChartTooSmall > Overflow)
            page_diag(
                DiagnosticCode::ChartTooSmall,
                Severity::Error,
                1,
                "p1",
                1,
                "pages[0].b",
                Some("lbl"),
            ),
            // [4] vs [5]: label ("a" < "b") beats message ("m2" > "m1")
            label_a_msg2,
            // [5] vs [6]: message ("m1" < "m2") breaks ties when all 7 prior fields match
            page_diag(
                DiagnosticCode::Overflow,
                Severity::Error,
                1,
                "p1",
                2,
                "pages[0].b",
                Some("b"),
            ),
            // [6] vs [7]: page_id ("p1" < "p2") beats label ("b" > "a")
            label_b_msg2,
            // [7] vs [8]: code (Overflow < ChartTooSmall) beats page_id ("p2" > "p1")
            page_diag(
                DiagnosticCode::Overflow,
                Severity::Error,
                1,
                "p2",
                2,
                "pages[0].b",
                Some("a"),
            ),
            // [8] vs [9]: severity (Error < Warning) beats ast_path ("b" > "a")
            page_diag(
                DiagnosticCode::ChartTooSmall,
                Severity::Error,
                1,
                "p1",
                2,
                "pages[0].b",
                Some("a"),
            ),
            // [9] vs [10]: page (1 < 2) beats severity (Warning > Error)
            warn,
            p2_err,
        ];

        // Test multiple permutations to prove determinism independent of input order.
        let mut reversed = expected.clone();
        reversed.reverse();
        sort_diagnostics(&mut reversed);
        assert_eq!(reversed, expected);

        let mut interleaved = Vec::with_capacity(expected.len());
        for idx in (0..expected.len()).step_by(2) {
            interleaved.push(expected[idx].clone());
        }
        for idx in (1..expected.len()).step_by(2).rev() {
            interleaved.push(expected[idx].clone());
        }
        sort_diagnostics(&mut interleaved);
        assert_eq!(interleaved, expected);
    }

    #[test]
    fn severity_and_diagnostic_code_as_str_match_serde_json_for_every_variant() {
        let all_severities = [Severity::Error, Severity::Warning];
        assert_eq!(all_severities.len(), 2);
        for severity in all_severities {
            let expected = match serde_json::to_value(severity) {
                Ok(serde_json::Value::String(s)) => s,
                other => panic!("expected string serialization for {severity:?}, got {other:?}"),
            };
            assert_eq!(severity.as_str(), expected);
        }

        let all_codes = [
            DiagnosticCode::Overflow,
            DiagnosticCode::UnboundedSize,
            DiagnosticCode::GridCollision,
            DiagnosticCode::GridOutOfBounds,
            DiagnosticCode::MissingGlyph,
            DiagnosticCode::ChartTooSmall,
            DiagnosticCode::ChartLabelCollision,
            DiagnosticCode::ConnectorCollision,
        ];
        assert_eq!(all_codes.len(), 8);
        for code in all_codes {
            let expected = match serde_json::to_value(code) {
                Ok(serde_json::Value::String(s)) => s,
                other => panic!("expected string serialization for {code:?}, got {other:?}"),
            };
            assert_eq!(code.as_str(), expected);
        }
    }
}
