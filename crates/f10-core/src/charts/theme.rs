//! Self-contained bound chart theme and physical viewport compactness resolution.

use crate::charts::scene::{ChartCompactMode, ChartError, ChartViewport};
use crate::geometry::Pt;
use crate::spec::Rgba;

/// Concrete chart font sizes for one viewport density mode (zero outer `title_size`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartTypographyScale {
    pub tick_size: Pt,
    pub axis_label_size: Pt,
    pub value_size: Pt,
    pub legend_size: Pt,
}

/// Regular and compact chart typography size scales.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartTypography {
    pub regular: ChartTypographyScale,
    pub compact: ChartTypographyScale,
}

/// Explicit viewport width/height thresholds (`<` triggers compact typography).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartCompactThresholds {
    pub narrow_width: Pt,
    pub short_height: Pt,
}

/// Explicit minimum readable plot area dimensions (`<` emits `CHART_TOO_SMALL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartMinPlotSize {
    pub width: Pt,
    pub height: Pt,
}

/// Complete, light-/dark-surface-safe bound chart theme (zero hardcoded defaults).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartTheme {
    pub font_families: Vec<String>,
    pub series: Vec<Rgba>,
    pub actual_color: Rgba,
    pub forecast_color: Rgba,
    pub positive_color: Rgba,
    pub negative_color: Rgba,
    pub muted_bar_color: Rgba,
    pub axis_color: Rgba,
    pub grid_color: Rgba,
    pub label_color: Rgba,
    pub muted_label_color: Rgba,
    pub forecast_zone_fill: Rgba,
    pub legend_card_fill: Rgba,
    pub legend_card_border: Rgba,
    pub callout_fill: Rgba,
    pub reference_line_color: Rgba,
    pub marker_halo_color: Rgba,
    pub compact_thresholds: ChartCompactThresholds,
    pub min_plot_size: ChartMinPlotSize,
    pub typography: ChartTypography,
}

/// Resolved viewport compactness flags and active typography scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedChartViewport {
    pub viewport: ChartViewport,
    pub is_narrow: bool,
    pub is_short: bool,
    pub is_compact: bool,
    pub typography: ChartTypographyScale,
}

impl ResolvedChartViewport {
    /// Returns the typed compactness mode derived from `is_narrow` and `is_short`.
    pub const fn compact_mode(self) -> ChartCompactMode {
        match (self.is_narrow, self.is_short) {
            (false, false) => ChartCompactMode::Regular,
            (true, false) => ChartCompactMode::Narrow,
            (false, true) => ChartCompactMode::Short,
            (true, true) => ChartCompactMode::NarrowAndShort,
        }
    }
}

impl ChartTheme {
    /// Validates all non-empty collections and strictly positive point dimensions.
    pub fn validate(&self) -> Result<(), ChartError> {
        if self.font_families.is_empty() {
            return Err(ChartError::InvalidTheme {
                message: "font_families must contain at least one font family".to_owned(),
            });
        }
        for (idx, family) in self.font_families.iter().enumerate() {
            if let Some(ctrl) = family.chars().find(|ch| ch.is_control()) {
                return Err(ChartError::InvalidTheme {
                    message: format!(
                        "font_families[{idx}] contains forbidden control character U+{:04X}",
                        u32::from(ctrl)
                    ),
                });
            }
            if family.trim().is_empty() {
                return Err(ChartError::InvalidTheme {
                    message: format!("font_families[{idx}] must not be blank"),
                });
            }
        }
        if self.series.is_empty() {
            return Err(ChartError::InvalidTheme {
                message: "series palette must contain at least one color".to_owned(),
            });
        }

        validate_positive_pt(
            "compact_thresholds",
            "narrow_width",
            self.compact_thresholds.narrow_width,
        )?;
        validate_positive_pt(
            "compact_thresholds",
            "short_height",
            self.compact_thresholds.short_height,
        )?;
        validate_positive_pt("min_plot_size", "width", self.min_plot_size.width)?;
        validate_positive_pt("min_plot_size", "height", self.min_plot_size.height)?;

        validate_typography_scale("typography.regular", self.typography.regular)?;
        validate_typography_scale("typography.compact", self.typography.compact)?;

        Ok(())
    }

    /// Validates this theme and resolves physical compactness (`<` threshold) for `viewport`.
    pub fn resolve_viewport(
        &self,
        viewport: ChartViewport,
    ) -> Result<ResolvedChartViewport, ChartError> {
        self.validate()?;
        let is_narrow = viewport.width() < self.compact_thresholds.narrow_width;
        let is_short = viewport.height() < self.compact_thresholds.short_height;
        let is_compact = is_narrow || is_short;
        let typography = if is_compact {
            self.typography.compact
        } else {
            self.typography.regular
        };
        Ok(ResolvedChartViewport {
            viewport,
            is_narrow,
            is_short,
            is_compact,
            typography,
        })
    }
}

fn validate_typography_scale(prefix: &str, scale: ChartTypographyScale) -> Result<(), ChartError> {
    validate_positive_pt(prefix, "tick_size", scale.tick_size)?;
    validate_positive_pt(prefix, "axis_label_size", scale.axis_label_size)?;
    validate_positive_pt(prefix, "value_size", scale.value_size)?;
    validate_positive_pt(prefix, "legend_size", scale.legend_size)?;
    Ok(())
}

fn validate_positive_pt(prefix: &str, field: &str, value: Pt) -> Result<(), ChartError> {
    if !value.is_positive() {
        return Err(ChartError::InvalidTheme {
            message: format!("`{prefix}.{field}` must be positive (got {})", value.get()),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::charts::scene::{ChartCompactMode, ChartError, ChartViewport};
    use crate::charts::theme::{
        ChartCompactThresholds, ChartMinPlotSize, ChartTheme, ChartTypography, ChartTypographyScale,
    };
    use crate::geometry::Pt;
    use crate::spec::Rgba;

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn rgb(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 255 }
    }

    fn sample_theme() -> ChartTheme {
        ChartTheme {
            font_families: vec!["Instrument Sans".to_owned()],
            series: vec![rgb(37, 99, 235), rgb(16, 185, 129)],
            actual_color: rgb(30, 58, 138),
            forecast_color: rgb(147, 197, 253),
            positive_color: rgb(22, 101, 52),
            negative_color: rgb(153, 27, 27),
            muted_bar_color: rgb(161, 161, 161),
            axis_color: rgb(100, 116, 139),
            grid_color: rgb(226, 232, 240),
            label_color: rgb(15, 23, 42),
            muted_label_color: rgb(71, 85, 105),
            forecast_zone_fill: Rgba {
                r: 241,
                g: 245,
                b: 249,
                a: 180,
            },
            legend_card_fill: Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 235,
            },
            legend_card_border: rgb(203, 213, 225),
            callout_fill: rgb(255, 255, 255),
            reference_line_color: rgb(100, 116, 139),
            marker_halo_color: rgb(255, 255, 255),
            compact_thresholds: ChartCompactThresholds {
                narrow_width: pt(300.0),
                short_height: pt(190.0),
            },
            min_plot_size: ChartMinPlotSize {
                width: pt(80.0),
                height: pt(50.0),
            },
            typography: ChartTypography {
                regular: ChartTypographyScale {
                    tick_size: pt(8.5),
                    axis_label_size: pt(9.0),
                    value_size: pt(8.5),
                    legend_size: pt(8.5),
                },
                compact: ChartTypographyScale {
                    tick_size: pt(7.0),
                    axis_label_size: pt(7.5),
                    value_size: pt(7.0),
                    legend_size: pt(7.0),
                },
            },
        }
    }

    #[test]
    fn scenario_3_viewport_compactness_thresholds_and_exact_boundary() {
        let theme = sample_theme();

        let narrow = theme
            .resolve_viewport(ChartViewport::new(pt(260.0), pt(240.0)).unwrap())
            .unwrap();
        assert!(narrow.is_narrow);
        assert!(!narrow.is_short);
        assert!(narrow.is_compact);
        assert_eq!(narrow.compact_mode(), ChartCompactMode::Narrow);
        assert_eq!(narrow.typography, theme.typography.compact);

        let short = theme
            .resolve_viewport(ChartViewport::new(pt(400.0), pt(160.0)).unwrap())
            .unwrap();
        assert!(!short.is_narrow);
        assert!(short.is_short);
        assert!(short.is_compact);
        assert_eq!(short.compact_mode(), ChartCompactMode::Short);
        assert_eq!(short.typography, theme.typography.compact);

        let narrow_and_short = theme
            .resolve_viewport(ChartViewport::new(pt(260.0), pt(160.0)).unwrap())
            .unwrap();
        assert!(narrow_and_short.is_narrow);
        assert!(narrow_and_short.is_short);
        assert!(narrow_and_short.is_compact);
        assert_eq!(
            narrow_and_short.compact_mode(),
            ChartCompactMode::NarrowAndShort
        );
        assert_eq!(narrow_and_short.typography, theme.typography.compact);

        let boundary = theme
            .resolve_viewport(ChartViewport::new(pt(300.0), pt(190.0)).unwrap())
            .unwrap();
        assert!(!boundary.is_narrow);
        assert!(!boundary.is_short);
        assert!(!boundary.is_compact);
        assert_eq!(boundary.compact_mode(), ChartCompactMode::Regular);
        assert_eq!(boundary.typography, theme.typography.regular);

        let regular = theme
            .resolve_viewport(ChartViewport::new(pt(420.0), pt(240.0)).unwrap())
            .unwrap();
        assert!(!regular.is_narrow);
        assert!(!regular.is_short);
        assert!(!regular.is_compact);
        assert_eq!(regular.compact_mode(), ChartCompactMode::Regular);
        assert_eq!(regular.typography, theme.typography.regular);
    }

    #[test]
    fn scenario_7_theme_validation_rejects_empty_collections_and_non_positive_dims() {
        let mut empty_fonts = sample_theme();
        empty_fonts.font_families.clear();
        assert!(matches!(
            empty_fonts.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));

        let mut blank_font = sample_theme();
        blank_font.font_families = vec!["   ".to_owned()];
        assert!(matches!(
            blank_font.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));

        let mut ctrl_font = sample_theme();
        ctrl_font.font_families = vec!["Sans\nBad".to_owned()];
        assert!(matches!(
            ctrl_font.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));

        let mut empty_series = sample_theme();
        empty_series.series.clear();
        assert!(matches!(
            empty_series.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));

        let mut bad_min_w = sample_theme();
        bad_min_w.min_plot_size.width = Pt::ZERO;
        assert!(matches!(
            bad_min_w.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));

        let mut bad_min_h = sample_theme();
        bad_min_h.min_plot_size.height = pt(-10.0);
        assert!(matches!(
            bad_min_h.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));

        let mut bad_thresh = sample_theme();
        bad_thresh.compact_thresholds.narrow_width = Pt::ZERO;
        assert!(matches!(
            bad_thresh.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));

        let mut bad_reg_typo = sample_theme();
        bad_reg_typo.typography.regular.tick_size = Pt::ZERO;
        assert!(matches!(
            bad_reg_typo.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));

        let mut bad_cmp_typo = sample_theme();
        bad_cmp_typo.typography.compact.legend_size = pt(-1.0);
        assert!(matches!(
            bad_cmp_typo.validate(),
            Err(ChartError::InvalidTheme { .. })
        ));
    }
}
