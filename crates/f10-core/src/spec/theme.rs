//! Canonical theme and text style JSON DTOs.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::spec::chart::ChartThemeSpec;
use crate::spec::table::TableStyleSpec;

/// Complete, self-contained theme entry in `DocumentSpec.themes`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemeSpec {
    pub colors: IndexMap<String, String>,
    pub fonts: IndexMap<String, Vec<String>>,
    pub text_styles: IndexMap<String, TextStyleSpec>,
    pub table_styles: IndexMap<String, TableStyleSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chart: Option<ChartThemeSpec>,
}

/// Named text style definition inside `ThemeSpec.text_styles`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextStyleSpec {
    pub font_role: String,
    pub size: f32,
    pub weight: u16,
    #[serde(default)]
    pub italic: bool,
    pub leading: f32,
    #[serde(default)]
    pub letter_spacing: f32,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strong_weight: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strong_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_color: Option<String>,
    #[serde(default)]
    pub link_underline: bool,
    #[serde(default)]
    pub tnum: bool,
}
