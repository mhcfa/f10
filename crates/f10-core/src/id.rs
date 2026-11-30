//! Dense deterministic compiler identifiers.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Dense 0-based AST node identifier assigned during Pass 1 ingest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(u32);

impl NodeId {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn as_u32(self) -> u32 {
        self.0
    }

    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Dense 0-based font blob identifier assigned in registration order within a `FontSet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FontBlobId(u32);

impl FontBlobId {
    pub(crate) const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn as_u32(self) -> u32 {
        self.0
    }

    pub const fn as_u64(self) -> u64 {
        self.0 as u64
    }

    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for FontBlobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Dense 0-based font face identifier assigned in `(blob registration, ascending face_index)` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FontFaceId(u32);

impl FontFaceId {
    pub(crate) const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn as_u32(self) -> u32 {
        self.0
    }

    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for FontFaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use crate::id::{FontBlobId, FontFaceId, NodeId};

    #[test]
    fn id_constructors_accessors_ordering_display_and_serde() {
        let n0 = NodeId::new(0);
        let n7 = NodeId::new(7);
        assert!(n0 < n7);
        assert_eq!(n7.as_u32(), 7);
        assert_eq!(n7.as_usize(), 7);
        assert_eq!(n7.to_string(), "7");
        assert_eq!(serde_json::to_string(&n7).unwrap(), "7");
        assert_eq!(serde_json::from_str::<NodeId>("7").unwrap(), n7);

        let b0 = FontBlobId::new(0);
        let b3 = FontBlobId::new(3);
        assert!(b0 < b3);
        assert_eq!(b3.as_u32(), 3);
        assert_eq!(b3.as_u64(), 3);
        assert_eq!(b3.as_usize(), 3);
        assert_eq!(b3.to_string(), "3");
        assert_eq!(serde_json::to_string(&b3).unwrap(), "3");
        assert_eq!(serde_json::from_str::<FontBlobId>("3").unwrap(), b3);

        let f0 = FontFaceId::new(0);
        let f5 = FontFaceId::new(5);
        assert!(f0 < f5);
        assert_eq!(f5.as_u32(), 5);
        assert_eq!(f5.as_usize(), 5);
        assert_eq!(f5.to_string(), "5");
        assert_eq!(serde_json::to_string(&f5).unwrap(), "5");
        assert_eq!(serde_json::from_str::<FontFaceId>("5").unwrap(), f5);
    }
}
