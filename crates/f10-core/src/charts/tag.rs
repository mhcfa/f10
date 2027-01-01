//! Semantic tagging types for `ChartScene` primitives (`ChartTag`, `ChartTarget`, `ChartPart`, `ChartGeometryAnchor`).

use serde::{Deserialize, Serialize};

use crate::geometry::{Point, Pt};

/// Semantic role classification derived exhaustively from `ChartTag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartRole {
    Chrome,
    Data,
    Mark,
}

/// Non-data chart frame element kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartChromeKind {
    ForecastZone,
    Grid,
    Axis,
    Legend,
    StageHeader,
}

/// Semantic sub-part of a targeted chart element or overlay mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartPart {
    Shape,
    Stroke,
    Connector,
    Marker,
    Arrowhead,
    Leader,
    Label,
    Backdrop,
}

/// Canonical camelCase mark kind across Cartesian and XY chart overlay marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartMarkKind {
    ReferenceLine,
    CategoryLine,
    Band,
    PointMarker,
    Callout,
    GrowthArrow,
    LineOverlay,
}

/// Geometric animation origin for data shapes and chart baselines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartGeometryAnchor {
    BaselineY(Pt),
    BaselineX(Pt),
    Center(Point),
}

/// Canonical 16-variant semantic target identifying a chart data element, container, or mark.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ChartTarget {
    #[serde(rename_all = "camelCase")]
    Bar {
        category_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    GroupedBar {
        category_index: usize,
        series_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    StackedSegment {
        category_index: usize,
        series_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    StackCategory {
        category_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    BridgeStep {
        step_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    Series {
        series_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    Range {
        range_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    XyPoint {
        series_index: usize,
        point_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    Slice {
        slice_index: usize,
    },
    DonutCenter {},
    #[serde(rename_all = "camelCase")]
    Tile {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group_index: Option<usize>,
        item_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    TreemapGroup {
        group_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    SankeyStage {
        stage_index: usize,
    },
    #[serde(rename_all = "camelCase")]
    SankeyNode {
        node_id: String,
    },
    #[serde(rename_all = "camelCase")]
    SankeyLink {
        source_id: String,
        target_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Mark {
        mark_index: usize,
    },
}

/// Invalid-state-free semantic tag attached to `ChartPrimitive::Tagged`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChartTag {
    Chrome(ChartChromeKind),
    Target {
        target: ChartTarget,
        part: ChartPart,
        anchor: Option<ChartGeometryAnchor>,
    },
}

impl ChartTag {
    /// Derives the semantic role (`Chrome`, `Data`, or `Mark`) exhaustively without wildcards.
    pub const fn role(&self) -> ChartRole {
        match self {
            Self::Chrome(_) => ChartRole::Chrome,
            Self::Target { target, .. } => match target {
                ChartTarget::Bar { .. }
                | ChartTarget::GroupedBar { .. }
                | ChartTarget::StackedSegment { .. }
                | ChartTarget::StackCategory { .. }
                | ChartTarget::BridgeStep { .. }
                | ChartTarget::Series { .. }
                | ChartTarget::Range { .. }
                | ChartTarget::XyPoint { .. }
                | ChartTarget::Slice { .. }
                | ChartTarget::DonutCenter {}
                | ChartTarget::Tile { .. }
                | ChartTarget::TreemapGroup { .. }
                | ChartTarget::SankeyStage { .. }
                | ChartTarget::SankeyNode { .. }
                | ChartTarget::SankeyLink { .. } => ChartRole::Data,
                ChartTarget::Mark { .. } => ChartRole::Mark,
            },
        }
    }

    /// Constructs a `ChartTag::Target` value.
    pub(crate) const fn target(
        target: ChartTarget,
        part: ChartPart,
        anchor: Option<ChartGeometryAnchor>,
    ) -> Self {
        Self::Target {
            target,
            part,
            anchor,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::charts::tag::{
        ChartChromeKind, ChartGeometryAnchor, ChartPart, ChartRole, ChartTag, ChartTarget,
    };
    use crate::geometry::{Point, Pt};

    #[test]
    fn chart_tag_role_maps_chrome_data_and_mark_exhaustively() {
        for chrome in [
            ChartChromeKind::ForecastZone,
            ChartChromeKind::Grid,
            ChartChromeKind::Axis,
            ChartChromeKind::Legend,
            ChartChromeKind::StageHeader,
        ] {
            assert_eq!(ChartTag::Chrome(chrome).role(), ChartRole::Chrome);
        }

        let data_targets = [
            ChartTarget::Bar { category_index: 0 },
            ChartTarget::GroupedBar {
                category_index: 1,
                series_index: 2,
            },
            ChartTarget::StackedSegment {
                category_index: 0,
                series_index: 1,
            },
            ChartTarget::StackCategory { category_index: 2 },
            ChartTarget::BridgeStep { step_index: 3 },
            ChartTarget::Series { series_index: 0 },
            ChartTarget::Range { range_index: 1 },
            ChartTarget::XyPoint {
                series_index: 0,
                point_index: 4,
            },
            ChartTarget::Slice { slice_index: 2 },
            ChartTarget::DonutCenter {},
            ChartTarget::Tile {
                group_index: None,
                item_index: 0,
            },
            ChartTarget::Tile {
                group_index: Some(1),
                item_index: 2,
            },
            ChartTarget::TreemapGroup { group_index: 0 },
            ChartTarget::SankeyStage { stage_index: 1 },
            ChartTarget::SankeyNode {
                node_id: "rev".to_owned(),
            },
            ChartTarget::SankeyLink {
                source_id: "rev".to_owned(),
                target_id: "gross".to_owned(),
            },
        ];
        for target in data_targets {
            let tag = ChartTag::target(
                target,
                ChartPart::Shape,
                Some(ChartGeometryAnchor::Center(Point {
                    x: Pt::ZERO,
                    y: Pt::ZERO,
                })),
            );
            assert_eq!(tag.role(), ChartRole::Data);
        }

        assert_eq!(
            ChartTag::target(ChartTarget::Mark { mark_index: 0 }, ChartPart::Stroke, None).role(),
            ChartRole::Mark
        );
    }

    #[test]
    fn chart_target_serde_round_trips_all_16_variants_in_canonical_camel_case() {
        let cases = [
            (
                ChartTarget::Bar { category_index: 2 },
                json!({ "kind": "bar", "categoryIndex": 2 }),
            ),
            (
                ChartTarget::GroupedBar {
                    category_index: 1,
                    series_index: 3,
                },
                json!({ "kind": "groupedBar", "categoryIndex": 1, "seriesIndex": 3 }),
            ),
            (
                ChartTarget::StackedSegment {
                    category_index: 0,
                    series_index: 2,
                },
                json!({ "kind": "stackedSegment", "categoryIndex": 0, "seriesIndex": 2 }),
            ),
            (
                ChartTarget::StackCategory { category_index: 4 },
                json!({ "kind": "stackCategory", "categoryIndex": 4 }),
            ),
            (
                ChartTarget::BridgeStep { step_index: 1 },
                json!({ "kind": "bridgeStep", "stepIndex": 1 }),
            ),
            (
                ChartTarget::Series { series_index: 0 },
                json!({ "kind": "series", "seriesIndex": 0 }),
            ),
            (
                ChartTarget::Range { range_index: 2 },
                json!({ "kind": "range", "rangeIndex": 2 }),
            ),
            (
                ChartTarget::XyPoint {
                    series_index: 1,
                    point_index: 5,
                },
                json!({ "kind": "xyPoint", "seriesIndex": 1, "pointIndex": 5 }),
            ),
            (
                ChartTarget::Slice { slice_index: 3 },
                json!({ "kind": "slice", "sliceIndex": 3 }),
            ),
            (
                ChartTarget::DonutCenter {},
                json!({ "kind": "donutCenter" }),
            ),
            (
                ChartTarget::Tile {
                    group_index: None,
                    item_index: 1,
                },
                json!({ "kind": "tile", "itemIndex": 1 }),
            ),
            (
                ChartTarget::Tile {
                    group_index: Some(2),
                    item_index: 1,
                },
                json!({ "kind": "tile", "groupIndex": 2, "itemIndex": 1 }),
            ),
            (
                ChartTarget::TreemapGroup { group_index: 0 },
                json!({ "kind": "treemapGroup", "groupIndex": 0 }),
            ),
            (
                ChartTarget::SankeyStage { stage_index: 2 },
                json!({ "kind": "sankeyStage", "stageIndex": 2 }),
            ),
            (
                ChartTarget::SankeyNode {
                    node_id: "n1".to_owned(),
                },
                json!({ "kind": "sankeyNode", "nodeId": "n1" }),
            ),
            (
                ChartTarget::SankeyLink {
                    source_id: "n1".to_owned(),
                    target_id: "n2".to_owned(),
                },
                json!({ "kind": "sankeyLink", "sourceId": "n1", "targetId": "n2" }),
            ),
            (
                ChartTarget::Mark { mark_index: 0 },
                json!({ "kind": "mark", "markIndex": 0 }),
            ),
        ];

        for (target, expected_json) in cases {
            let actual = serde_json::to_value(&target).unwrap();
            assert_eq!(actual, expected_json);
            let round_tripped: ChartTarget = serde_json::from_value(actual).unwrap();
            assert_eq!(round_tripped, target);
        }
    }
}
