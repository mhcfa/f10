//! Self-contained bound chart theme and physical viewport compactness resolution.

use std::cmp::Ordering;

use crate::charts::scene::{ChartCompactMode, ChartError, ChartViewport};
use crate::geometry::Pt;
use crate::spec::{Rgba, SeriesEmphasis};

const SRGB_LINEAR_THRESHOLD: f64 = 0.04045;

/// Minimum WCAG 2.1 contrast ratio required to keep a semantically tinted chart label color.
pub(crate) const MIN_COLORED_LABEL_CONTRAST: f64 = 3.0;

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

/// Line stroke widths in `pt` for one viewport density mode across `SeriesEmphasis` tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartLineWidthScale {
    pub primary: Pt,
    pub secondary: Pt,
    pub muted: Pt,
}

impl ChartLineWidthScale {
    /// Returns the stroke width for `emphasis`.
    pub const fn for_emphasis(self, emphasis: SeriesEmphasis) -> Pt {
        match emphasis {
            SeriesEmphasis::Primary => self.primary,
            SeriesEmphasis::Secondary => self.secondary,
            SeriesEmphasis::Muted => self.muted,
        }
    }
}

/// Regular and compact chart line stroke width scales.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartLineWidths {
    pub regular: ChartLineWidthScale,
    pub compact: ChartLineWidthScale,
}

impl ChartLineWidths {
    /// Built-in editorial default line stroke widths (`2.0 / 1.4 / 0.95pt` regular;
    /// `1.6 / 1.15 / 0.8pt` compact).
    pub const DEFAULT: Self = Self {
        regular: ChartLineWidthScale {
            primary: Pt::from_positive_const(2.0),
            secondary: Pt::from_positive_const(1.4),
            muted: Pt::from_positive_const(0.95),
        },
        compact: ChartLineWidthScale {
            primary: Pt::from_positive_const(1.6),
            secondary: Pt::from_positive_const(1.15),
            muted: Pt::from_positive_const(0.8),
        },
    };
}

impl Default for ChartLineWidths {
    fn default() -> Self {
        Self::DEFAULT
    }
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
    pub line_widths: ChartLineWidths,
}

/// Resolved viewport compactness flags, active typography scale, and active line stroke widths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedChartViewport {
    pub viewport: ChartViewport,
    pub is_narrow: bool,
    pub is_short: bool,
    pub is_compact: bool,
    pub typography: ChartTypographyScale,
    pub line_widths: ChartLineWidthScale,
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
        validate_line_width_scale("line_widths.regular", self.line_widths.regular)?;
        validate_line_width_scale("line_widths.compact", self.line_widths.compact)?;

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
        let line_widths = if is_compact {
            self.line_widths.compact
        } else {
            self.line_widths.regular
        };
        Ok(ResolvedChartViewport {
            viewport,
            is_narrow,
            is_short,
            is_compact,
            typography,
            line_widths,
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

fn validate_line_width_scale(prefix: &str, scale: ChartLineWidthScale) -> Result<(), ChartError> {
    validate_positive_pt(prefix, "primary", scale.primary)?;
    validate_positive_pt(prefix, "secondary", scale.secondary)?;
    validate_positive_pt(prefix, "muted", scale.muted)?;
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

fn rgba_to_unit_rgb(color: Rgba) -> [f64; 3] {
    [
        f64::from(color.r) / 255.0,
        f64::from(color.g) / 255.0,
        f64::from(color.b) / 255.0,
    ]
}

fn composite_srgb(fg: Rgba, [bg_r, bg_g, bg_b]: [f64; 3]) -> [f64; 3] {
    let fr = f64::from(fg.r) / 255.0;
    let fg_g = f64::from(fg.g) / 255.0;
    let fb = f64::from(fg.b) / 255.0;
    if fg.a == 255 {
        return [fr, fg_g, fb];
    }
    let alpha = f64::from(fg.a) / 255.0;
    let inv = 1.0 - alpha;
    [
        fr * alpha + bg_r * inv,
        fg_g * alpha + bg_g * inv,
        fb * alpha + bg_b * inv,
    ]
}

fn linearize_srgb_channel(channel: f64) -> f64 {
    if channel <= SRGB_LINEAR_THRESHOLD {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance([r, g, b]: [f64; 3]) -> f64 {
    0.2126 * linearize_srgb_channel(r)
        + 0.7152 * linearize_srgb_channel(g)
        + 0.0722 * linearize_srgb_channel(b)
}

fn contrast_ratio(l1: f64, l2: f64) -> f64 {
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Computes the WCAG 2.1 contrast ratio of `fg` alpha-composited in sRGB over opaque `bg`.
pub(crate) fn contrast_ratio_over_bg(fg: Rgba, bg: Rgba) -> f64 {
    let bg_rgb = rgba_to_unit_rgb(bg);
    let fg_rgb = composite_srgb(fg, bg_rgb);
    contrast_ratio(relative_luminance(fg_rgb), relative_luminance(bg_rgb))
}

/// Selects between `primary` and `alt` by higher WCAG 2.1 sRGB contrast ratio against `bg`
/// (alpha-compositing `bg` over `canvas`, then compositing candidates over the effective surface),
/// breaking exact ties deterministically toward `primary`.
pub(crate) fn choose_contrasting_color(bg: Rgba, canvas: Rgba, primary: Rgba, alt: Rgba) -> Rgba {
    let effective_bg = composite_srgb(bg, rgba_to_unit_rgb(canvas));
    let bg_lum = relative_luminance(effective_bg);
    let primary_contrast = contrast_ratio(
        relative_luminance(composite_srgb(primary, effective_bg)),
        bg_lum,
    );
    let alt_contrast = contrast_ratio(
        relative_luminance(composite_srgb(alt, effective_bg)),
        bg_lum,
    );
    if primary_contrast.total_cmp(&alt_contrast) != Ordering::Less {
        primary
    } else {
        alt
    }
}

/// Returns `preferred` when its WCAG 2.1 contrast over `background` reaches
/// `MIN_COLORED_LABEL_CONTRAST` (`3.0:1`) or is at least as high as `fallback`; otherwise returns
/// `fallback`.
pub(crate) fn resolve_legible_label_color(
    preferred: Rgba,
    background: Rgba,
    fallback: Rgba,
) -> Rgba {
    let preferred_cr = contrast_ratio_over_bg(preferred, background);
    if preferred_cr >= MIN_COLORED_LABEL_CONTRAST {
        return preferred;
    }
    let fallback_cr = contrast_ratio_over_bg(fallback, background);
    if preferred_cr.total_cmp(&fallback_cr) != Ordering::Less {
        preferred
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use crate::charts::scene::{ChartCompactMode, ChartError, ChartViewport};
    use crate::charts::theme::{
        ChartCompactThresholds, ChartLineWidthScale, ChartLineWidths, ChartMinPlotSize, ChartTheme,
        ChartTypography, ChartTypographyScale,
    };
    use crate::geometry::Pt;
    use crate::spec::{Rgba, SeriesEmphasis};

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
            line_widths: ChartLineWidths::default(),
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
        assert_eq!(narrow.line_widths, theme.line_widths.compact);

        let short = theme
            .resolve_viewport(ChartViewport::new(pt(400.0), pt(160.0)).unwrap())
            .unwrap();
        assert!(!short.is_narrow);
        assert!(short.is_short);
        assert!(short.is_compact);
        assert_eq!(short.compact_mode(), ChartCompactMode::Short);
        assert_eq!(short.typography, theme.typography.compact);
        assert_eq!(short.line_widths, theme.line_widths.compact);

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
        assert_eq!(narrow_and_short.line_widths, theme.line_widths.compact);

        let boundary = theme
            .resolve_viewport(ChartViewport::new(pt(300.0), pt(190.0)).unwrap())
            .unwrap();
        assert!(!boundary.is_narrow);
        assert!(!boundary.is_short);
        assert!(!boundary.is_compact);
        assert_eq!(boundary.compact_mode(), ChartCompactMode::Regular);
        assert_eq!(boundary.typography, theme.typography.regular);
        assert_eq!(boundary.line_widths, theme.line_widths.regular);

        let regular = theme
            .resolve_viewport(ChartViewport::new(pt(420.0), pt(240.0)).unwrap())
            .unwrap();
        assert!(!regular.is_narrow);
        assert!(!regular.is_short);
        assert!(!regular.is_compact);
        assert_eq!(regular.compact_mode(), ChartCompactMode::Regular);
        assert_eq!(regular.typography, theme.typography.regular);
        assert_eq!(regular.line_widths, theme.line_widths.regular);
    }

    #[test]
    fn default_line_widths_and_for_emphasis_match_editorial_contract() {
        let defaults = ChartLineWidths::default();
        assert_eq!(
            defaults.regular,
            ChartLineWidthScale {
                primary: pt(2.0),
                secondary: pt(1.4),
                muted: pt(0.95),
            }
        );
        assert_eq!(
            defaults.compact,
            ChartLineWidthScale {
                primary: pt(1.6),
                secondary: pt(1.15),
                muted: pt(0.8),
            }
        );
        assert_eq!(
            defaults.regular.for_emphasis(SeriesEmphasis::Primary),
            pt(2.0)
        );
        assert_eq!(
            defaults.regular.for_emphasis(SeriesEmphasis::Secondary),
            pt(1.4)
        );
        assert_eq!(
            defaults.regular.for_emphasis(SeriesEmphasis::Muted),
            pt(0.95)
        );
        assert_eq!(
            defaults.compact.for_emphasis(SeriesEmphasis::Primary),
            pt(1.6)
        );
        assert_eq!(
            defaults.compact.for_emphasis(SeriesEmphasis::Secondary),
            pt(1.15)
        );
        assert_eq!(
            defaults.compact.for_emphasis(SeriesEmphasis::Muted),
            pt(0.8)
        );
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

        for (mutator, expected_field) in [
            (
                (|t: &mut ChartTheme| t.line_widths.regular.primary = Pt::ZERO)
                    as fn(&mut ChartTheme),
                "line_widths.regular.primary",
            ),
            (
                |t: &mut ChartTheme| t.line_widths.regular.secondary = pt(-0.5),
                "line_widths.regular.secondary",
            ),
            (
                |t: &mut ChartTheme| t.line_widths.regular.muted = Pt::ZERO,
                "line_widths.regular.muted",
            ),
            (
                |t: &mut ChartTheme| t.line_widths.compact.primary = pt(-1.0),
                "line_widths.compact.primary",
            ),
            (
                |t: &mut ChartTheme| t.line_widths.compact.secondary = Pt::ZERO,
                "line_widths.compact.secondary",
            ),
            (
                |t: &mut ChartTheme| t.line_widths.compact.muted = pt(-0.2),
                "line_widths.compact.muted",
            ),
        ] {
            let mut bad_lw = sample_theme();
            mutator(&mut bad_lw);
            match bad_lw.validate() {
                Err(ChartError::InvalidTheme { message }) => {
                    assert!(
                        message.contains(expected_field),
                        "expected `{expected_field}` in error: {message}"
                    );
                }
                other => panic!("expected InvalidTheme for `{expected_field}`, got {other:?}"),
            }
        }
    }

    #[test]
    fn scenario_5_contrast_helpers_composite_alpha_and_enforce_threshold() {
        use crate::charts::theme::{
            MIN_COLORED_LABEL_CONTRAST, choose_contrasting_color, contrast_ratio_over_bg,
            resolve_legible_label_color,
        };

        let white = rgb(255, 255, 255);
        let dark_canvas = rgb(23, 23, 23);
        let dark_text = rgb(38, 38, 38);
        let light_s2 = rgb(41, 132, 209); // #2984D1 (~3.95:1 on #FFFFFF)
        let light_s3 = rgb(157, 195, 230); // #9DC3E6 (~1.84:1 on #FFFFFF)
        let faint_gray = rgb(238, 238, 238); // #EEEEEE on #FFFFFF

        assert!(contrast_ratio_over_bg(light_s2, white) >= MIN_COLORED_LABEL_CONTRAST);
        assert!(contrast_ratio_over_bg(light_s3, white) < MIN_COLORED_LABEL_CONTRAST);

        assert_eq!(
            resolve_legible_label_color(light_s2, white, dark_text),
            light_s2
        );
        assert_eq!(
            resolve_legible_label_color(light_s3, white, dark_text),
            dark_text
        );
        assert_eq!(
            resolve_legible_label_color(faint_gray, white, dark_text),
            dark_text
        );
        // When both preferred and fallback are below 3.0:1, keep preferred if it has >= contrast.
        assert_eq!(
            resolve_legible_label_color(light_s3, white, faint_gray),
            light_s3
        );
        // Exact tie below 3.0:1 keeps preferred.
        assert_eq!(
            resolve_legible_label_color(light_s3, white, light_s3),
            light_s3
        );
        // Translucent foreground alpha-composites over background canvas.
        let translucent_ink = Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 25,
        };
        assert!(contrast_ratio_over_bg(translucent_ink, white) < MIN_COLORED_LABEL_CONTRAST);
        assert_eq!(
            resolve_legible_label_color(translucent_ink, white, dark_text),
            dark_text
        );
        // Dark palette series on #171717 all pass >= 3.0:1.
        for s in [
            rgb(75, 136, 201),  // #4B88C9
            rgb(149, 199, 245), // #95C7F5
            rgb(210, 230, 250), // #D2E6FA
            rgb(63, 182, 168),  // #3FB6A8
            rgb(115, 115, 115), // #737373
        ] {
            assert_eq!(
                resolve_legible_label_color(s, dark_canvas, rgb(229, 229, 229)),
                s
            );
        }
        // Translucent dark navy surface composited over white canvas picks dark label vs white.
        let translucent_navy = Rgba {
            r: 0,
            g: 53,
            b: 107,
            a: 40,
        };
        assert_eq!(
            choose_contrasting_color(translucent_navy, white, dark_text, white),
            dark_text
        );
    }
}
