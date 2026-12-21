//! Validated domain identifier newtypes constructed exclusively by Pass 1 ingest.

use std::borrow::Borrow;
use std::fmt;

use serde::Serialize;

macro_rules! define_spec_id {
    (
        $(#[$meta:meta])*
        pub struct $name:ident;
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub(crate) fn new_unchecked(raw: String) -> Self {
                Self(raw)
            }

            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.0.as_str()
            }
        }

        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                self.0.as_str()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.0.as_str())
            }
        }
    };
}

define_spec_id! {
    /// Validated theme registry identifier (`Document.themes` key).
    pub struct ThemeId;
}

define_spec_id! {
    /// Validated theme color token identifier (forbids leading `'#'`).
    pub struct ColorId;
}

define_spec_id! {
    /// Validated theme font role identifier (`Theme.fonts` key).
    pub struct FontRoleId;
}

define_spec_id! {
    /// Validated theme text style identifier (`Theme.textStyles` key).
    pub struct TextStyleId;
}

define_spec_id! {
    /// Validated theme table style identifier (`Theme.tableStyles` key).
    pub struct TableStyleId;
}

define_spec_id! {
    /// Validated page identifier (`Page.id`; forbids `'#'` and whitespace).
    pub struct PageId;
}

define_spec_id! {
    /// Validated image asset key (`ImageSpec.key`).
    pub struct AssetKey;
}

define_spec_id! {
    /// Validated box anchor identifier (`BoxSpec.anchor`; forbids `'#'` and whitespace).
    pub struct AnchorId;
}

define_spec_id! {
    /// Validated page-unique node identifier (`NodeSpec.id`; forbids `'#'` and whitespace).
    pub struct ElementId;
}

define_spec_id! {
    /// Validated page-unique inline span identifier (`InlineSpec::Span.id`; forbids `'#'` and whitespace).
    pub struct SpanId;
}
