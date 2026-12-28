//! Pass 2 chart theme and chart preset binding (resolving color tokens and canonical font stacks).

use std::sync::Arc;

use indexmap::IndexMap;

use crate::charts::{
    AreaSeriesInput, BandMark, BandSpan, BarHighlightInput, BarSeriesInput, BubbleInput,
    BubblePointInput, BubbleSeriesInput, CalloutMark, CategoryLineMark, ChartMark, ChartRenderSpec,
    ChartTheme, DivergingFootballFieldRangeInput, DonutInput, FootballFieldInput,
    FootballFieldMode, FootballFieldRangeInput, GroupedBarsInput, GroupedHorizontalBarsInput,
    GroupedTreemapInput, GrowthArrowMark, HorizontalBarsInput, LineOverlayAxis, LineOverlayMark,
    LineSeriesInput, MultiScenarioLinesInput, PieInput, PieSliceInput, PointMarkerMark,
    ReferenceLineMark, SankeyInput, SankeyLinkInput, SankeyNodeInput, SankeyStageInput,
    ScatterInput, ScatterPointInput, ScatterSeriesInput, StackedAreaInput,
    StackedHorizontalBarsInput, StackedTimelineBarsInput, TimelineBarsInput, TreemapGroupInput,
    TreemapInput, TreemapItemInput, VarianceBridgeInput, VarianceBridgeStepInput, XyBandMark,
    XyBandSpan, XyCalloutMark, XyChartMark, XyLinePointInput, XyLineSeriesInput, XyLinesInput,
    XyPointMarkerMark, XyReferenceLineMark,
};
use crate::compiler::bind::hydrate::{
    FontStackInterner, PathNode, resolve_color, resolve_optional_color,
};
use crate::compiler::bind::{BoundChart, BoundTheme, FontStackId};
use crate::compiler::ingest::chart::{
    ValidatedAreaSeries, ValidatedBandSpan, ValidatedBarSeries, ValidatedChart, ValidatedChartMark,
    ValidatedChartSpec, ValidatedChartTheme, ValidatedFootballFieldMode, ValidatedLineOverlayAxis,
    ValidatedPieSlice, ValidatedTreemapItem, ValidatedXyBandSpan, ValidatedXyChartMark,
};
use crate::error::F10Error;
use crate::spec::{ColorId, FontRoleId, Rgba, ThemeId};

pub(super) fn bind_chart_theme(
    theme_id: &ThemeId,
    chart: &ValidatedChartTheme,
    colors: &IndexMap<ColorId, Rgba>,
    fonts: &IndexMap<FontRoleId, FontStackId>,
    interner: &FontStackInterner,
) -> Result<ChartTheme, F10Error> {
    let chart_path = PathNode::ChartTheme(theme_id);
    let font_stack_id =
        fonts
            .get(&chart.font_role)
            .copied()
            .ok_or_else(|| F10Error::UnknownFontRole {
                ast_path: chart_path.field("fontRole").to_path_string(),
                theme: theme_id.as_str().to_owned(),
                role: chart.font_role.as_str().to_owned(),
            })?;
    let font_families = interner
        .stack(font_stack_id)
        .ok_or_else(|| F10Error::UnknownFontRole {
            ast_path: chart_path.field("fontRole").to_path_string(),
            theme: theme_id.as_str().to_owned(),
            role: chart.font_role.as_str().to_owned(),
        })?
        .families
        .iter()
        .map(|f| f.canonical_name.clone())
        .collect();

    let series_path = chart_path.field("series");
    let mut series = Vec::with_capacity(chart.series.len());
    for (idx, color_spec) in chart.series.iter().enumerate() {
        series.push(resolve_color(
            color_spec,
            theme_id,
            colors,
            series_path.index(idx),
        )?);
    }

    Ok(ChartTheme {
        font_families,
        series,
        actual_color: resolve_color(
            &chart.actual_color,
            theme_id,
            colors,
            chart_path.field("actualColor"),
        )?,
        forecast_color: resolve_color(
            &chart.forecast_color,
            theme_id,
            colors,
            chart_path.field("forecastColor"),
        )?,
        positive_color: resolve_color(
            &chart.positive_color,
            theme_id,
            colors,
            chart_path.field("positiveColor"),
        )?,
        negative_color: resolve_color(
            &chart.negative_color,
            theme_id,
            colors,
            chart_path.field("negativeColor"),
        )?,
        muted_bar_color: resolve_color(
            &chart.muted_bar_color,
            theme_id,
            colors,
            chart_path.field("mutedBarColor"),
        )?,
        axis_color: resolve_color(
            &chart.axis_color,
            theme_id,
            colors,
            chart_path.field("axisColor"),
        )?,
        grid_color: resolve_color(
            &chart.grid_color,
            theme_id,
            colors,
            chart_path.field("gridColor"),
        )?,
        label_color: resolve_color(
            &chart.label_color,
            theme_id,
            colors,
            chart_path.field("labelColor"),
        )?,
        muted_label_color: resolve_color(
            &chart.muted_label_color,
            theme_id,
            colors,
            chart_path.field("mutedLabelColor"),
        )?,
        forecast_zone_fill: resolve_color(
            &chart.forecast_zone_fill,
            theme_id,
            colors,
            chart_path.field("forecastZoneFill"),
        )?,
        legend_card_fill: resolve_color(
            &chart.legend_card_fill,
            theme_id,
            colors,
            chart_path.field("legendCardFill"),
        )?,
        legend_card_border: resolve_color(
            &chart.legend_card_border,
            theme_id,
            colors,
            chart_path.field("legendCardBorder"),
        )?,
        callout_fill: resolve_color(
            &chart.callout_fill,
            theme_id,
            colors,
            chart_path.field("calloutFill"),
        )?,
        reference_line_color: resolve_color(
            &chart.reference_line_color,
            theme_id,
            colors,
            chart_path.field("referenceLineColor"),
        )?,
        marker_halo_color: resolve_color(
            &chart.marker_halo_color,
            theme_id,
            colors,
            chart_path.field("markerHaloColor"),
        )?,
        compact_thresholds: chart.compact_thresholds,
        min_plot_size: chart.min_plot_size,
        typography: chart.typography,
        line_widths: chart.line_widths,
    })
}

pub(super) fn bind_chart(
    chart: ValidatedChart,
    theme_id: &ThemeId,
    theme: &BoundTheme,
    ast_path: PathNode<'_>,
) -> Result<BoundChart, F10Error> {
    let Some(chart_theme) = theme.chart.as_ref() else {
        return Err(F10Error::MissingChartTheme {
            ast_path: ast_path.to_path_string(),
            theme: theme_id.as_str().to_owned(),
        });
    };

    let spec_path = ast_path.field("spec");
    let spec = match chart.spec {
        ValidatedChartSpec::TimelineBars(tb) => {
            let actual_color = resolve_optional_color(
                tb.actual_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("actualColor"),
            )?;
            let forecast_color = resolve_optional_color(
                tb.forecast_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("forecastColor"),
            )?;
            let highlights_path = spec_path.field("highlights");
            let mut highlights = Vec::with_capacity(tb.highlights.len());
            for (g_idx, group) in tb.highlights.into_iter().enumerate() {
                let color = resolve_color(
                    &group.color,
                    theme_id,
                    &theme.colors,
                    highlights_path.index(g_idx).field("color"),
                )?;
                highlights.push(BarHighlightInput {
                    indices: group.indices,
                    color,
                    label: group.label,
                });
            }
            let marks =
                bind_chart_marks(tb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::TimelineBars(TimelineBarsInput {
                categories: tb.categories,
                values: tb.values,
                style: tb.style,
                forecast_start: tb.forecast_start,
                actual_color,
                forecast_color,
                actual_label: tb.actual_label,
                forecast_label: tb.forecast_label,
                highlights,
                axis_label: tb.axis_label,
                value_fmt: tb.value_fmt,
                y_lim: tb.y_lim,
                value_label_mode: tb.value_label_mode,
                value_labels: tb.value_labels,
                category_tick_step: tb.category_tick_step,
                legend_loc: tb.legend_loc,
                legend_ncol: tb.legend_ncol,
                chrome: tb.chrome,
                marks,
            })
        }
        ValidatedChartSpec::StackedTimelineBars(stb) => {
            let series = bind_bar_series(
                stb.series,
                theme_id,
                &theme.colors,
                spec_path.field("series"),
            )?;
            let marks =
                bind_chart_marks(stb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::StackedTimelineBars(StackedTimelineBarsInput {
                categories: stb.categories,
                series,
                forecast_start: stb.forecast_start,
                axis_label: stb.axis_label,
                value_fmt: stb.value_fmt,
                y_lim: stb.y_lim,
                show_totals: stb.show_totals,
                total_labels: stb.total_labels,
                segment_labels: stb.segment_labels,
                end_labels: stb.end_labels,
                category_tick_step: stb.category_tick_step,
                legend_loc: stb.legend_loc,
                legend_ncol: stb.legend_ncol,
                chrome: stb.chrome,
                marks,
            })
        }
        ValidatedChartSpec::GroupedBars(gb) => {
            let series = bind_bar_series(
                gb.series,
                theme_id,
                &theme.colors,
                spec_path.field("series"),
            )?;
            let marks =
                bind_chart_marks(gb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::GroupedBars(GroupedBarsInput {
                categories: gb.categories,
                series,
                axis_label: gb.axis_label,
                value_fmt: gb.value_fmt,
                y_lim: gb.y_lim,
                value_label_mode: gb.value_label_mode,
                category_tick_step: gb.category_tick_step,
                legend_loc: gb.legend_loc,
                legend_ncol: gb.legend_ncol,
                chrome: gb.chrome,
                marks,
            })
        }
        ValidatedChartSpec::MultiScenarioLines(msl) => {
            let series_path = spec_path.field("series");
            let mut series = Vec::with_capacity(msl.series.len());
            for (idx, s) in msl.series.into_iter().enumerate() {
                let s_path = series_path.index(idx);
                let color = resolve_optional_color(
                    s.color.as_ref(),
                    theme_id,
                    &theme.colors,
                    s_path.field("color"),
                )?;
                series.push(LineSeriesInput {
                    name: s.name,
                    values: s.values,
                    color,
                    line_style: s.line_style,
                    marker: s.marker,
                    emphasis: s.emphasis,
                    marker_placement: s.marker_placement,
                });
            }
            let marks =
                bind_chart_marks(msl.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::MultiScenarioLines(MultiScenarioLinesInput {
                categories: msl.categories,
                series,
                forecast_start: msl.forecast_start,
                axis_label: msl.axis_label,
                value_fmt: msl.value_fmt,
                y_lim: msl.y_lim,
                domain_mode: msl.domain_mode,
                gap_mode: msl.gap_mode,
                interpolation: msl.interpolation,
                end_labels: msl.end_labels,
                category_tick_step: msl.category_tick_step,
                legend_loc: msl.legend_loc,
                legend_ncol: msl.legend_ncol,
                chrome: msl.chrome,
                marks,
            })
        }
        ValidatedChartSpec::StackedArea(sa) => {
            let series = bind_area_series(
                sa.series,
                theme_id,
                &theme.colors,
                spec_path.field("series"),
            )?;
            let marks =
                bind_chart_marks(sa.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::StackedArea(StackedAreaInput {
                categories: sa.categories,
                series,
                forecast_start: sa.forecast_start,
                axis_label: sa.axis_label,
                value_fmt: sa.value_fmt,
                y_lim: sa.y_lim,
                fill_opacity: sa.fill_opacity,
                stack_mode: sa.stack_mode,
                end_labels: sa.end_labels,
                category_tick_step: sa.category_tick_step,
                legend_loc: sa.legend_loc,
                legend_ncol: sa.legend_ncol,
                chrome: sa.chrome,
                marks,
            })
        }
        ValidatedChartSpec::VarianceBridge(vb) => {
            let total_color = resolve_optional_color(
                vb.total_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("totalColor"),
            )?;
            let positive_color = resolve_optional_color(
                vb.positive_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("positiveColor"),
            )?;
            let negative_color = resolve_optional_color(
                vb.negative_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("negativeColor"),
            )?;
            let steps_path = spec_path.field("steps");
            let mut steps = Vec::with_capacity(vb.steps.len());
            for (idx, step) in vb.steps.into_iter().enumerate() {
                let color = resolve_optional_color(
                    step.color.as_ref(),
                    theme_id,
                    &theme.colors,
                    steps_path.index(idx).field("color"),
                )?;
                steps.push(VarianceBridgeStepInput {
                    label: step.label,
                    kind: step.kind,
                    value: step.value,
                    color,
                    value_label: step.value_label,
                });
            }
            let marks =
                bind_chart_marks(vb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::VarianceBridge(VarianceBridgeInput {
                steps,
                total_color,
                positive_color,
                negative_color,
                total_label: vb.total_label,
                positive_label: vb.positive_label,
                negative_label: vb.negative_label,
                axis_label: vb.axis_label,
                value_fmt: vb.value_fmt,
                y_lim: vb.y_lim,
                value_label_mode: vb.value_label_mode,
                category_tick_step: vb.category_tick_step,
                legend_loc: vb.legend_loc,
                legend_ncol: vb.legend_ncol,
                chrome: vb.chrome,
                marks,
            })
        }
        ValidatedChartSpec::HorizontalBars(hb) => {
            let bar_color = resolve_optional_color(
                hb.bar_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("barColor"),
            )?;
            let positive_color = resolve_optional_color(
                hb.positive_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("positiveColor"),
            )?;
            let negative_color = resolve_optional_color(
                hb.negative_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("negativeColor"),
            )?;
            let highlight_color = resolve_optional_color(
                hb.highlight_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("highlightColor"),
            )?;
            let marks =
                bind_chart_marks(hb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::HorizontalBars(HorizontalBarsInput {
                categories: hb.categories,
                values: hb.values,
                style: hb.style,
                color_mode: hb.color_mode,
                highlight_index: hb.highlight_index,
                bar_color,
                positive_color,
                negative_color,
                highlight_color,
                bar_label: hb.bar_label,
                positive_label: hb.positive_label,
                negative_label: hb.negative_label,
                highlight_label: hb.highlight_label,
                axis_label: hb.axis_label,
                value_fmt: hb.value_fmt,
                x_lim: hb.x_lim,
                value_label_mode: hb.value_label_mode,
                value_labels: hb.value_labels,
                legend_loc: hb.legend_loc,
                legend_ncol: hb.legend_ncol,
                chrome: hb.chrome,
                marks,
            })
        }
        ValidatedChartSpec::GroupedHorizontalBars(ghb) => {
            let series = bind_bar_series(
                ghb.series,
                theme_id,
                &theme.colors,
                spec_path.field("series"),
            )?;
            let marks =
                bind_chart_marks(ghb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::GroupedHorizontalBars(GroupedHorizontalBarsInput {
                categories: ghb.categories,
                series,
                axis_label: ghb.axis_label,
                value_fmt: ghb.value_fmt,
                x_lim: ghb.x_lim,
                value_label_mode: ghb.value_label_mode,
                legend_loc: ghb.legend_loc,
                legend_ncol: ghb.legend_ncol,
                chrome: ghb.chrome,
                marks,
            })
        }
        ValidatedChartSpec::StackedHorizontalBars(shb) => {
            let series = bind_bar_series(
                shb.series,
                theme_id,
                &theme.colors,
                spec_path.field("series"),
            )?;
            let marks =
                bind_chart_marks(shb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::StackedHorizontalBars(StackedHorizontalBarsInput {
                categories: shb.categories,
                series,
                axis_label: shb.axis_label,
                value_fmt: shb.value_fmt,
                x_lim: shb.x_lim,
                show_totals: shb.show_totals,
                total_labels: shb.total_labels,
                segment_labels: shb.segment_labels,
                legend_loc: shb.legend_loc,
                legend_ncol: shb.legend_ncol,
                chrome: shb.chrome,
                marks,
            })
        }
        ValidatedChartSpec::FootballField(ff) => {
            let ranges_path = spec_path.field("ranges");
            let mode = match ff.mode {
                ValidatedFootballFieldMode::Uniform {
                    ranges: raw_ranges,
                    bar_color,
                    range_label,
                } => {
                    let mut ranges = Vec::with_capacity(raw_ranges.len());
                    for (idx, range) in raw_ranges.into_iter().enumerate() {
                        let color = resolve_optional_color(
                            range.color.as_ref(),
                            theme_id,
                            &theme.colors,
                            ranges_path.index(idx).field("color"),
                        )?;
                        ranges.push(FootballFieldRangeInput {
                            label: range.label,
                            low: range.low,
                            high: range.high,
                            midpoint: range.midpoint,
                            color,
                        });
                    }
                    let bar_color = resolve_optional_color(
                        bar_color.as_ref(),
                        theme_id,
                        &theme.colors,
                        spec_path.field("barColor"),
                    )?;
                    FootballFieldMode::Uniform {
                        ranges,
                        bar_color,
                        range_label,
                    }
                }
                ValidatedFootballFieldMode::Diverging {
                    ranges: raw_ranges,
                    low_color,
                    high_color,
                    low_label,
                    high_label,
                } => {
                    let mut ranges = Vec::with_capacity(raw_ranges.len());
                    for (idx, range) in raw_ranges.into_iter().enumerate() {
                        let range_path = ranges_path.index(idx);
                        let low_color = resolve_optional_color(
                            range.low_color.as_ref(),
                            theme_id,
                            &theme.colors,
                            range_path.field("lowColor"),
                        )?;
                        let high_color = resolve_optional_color(
                            range.high_color.as_ref(),
                            theme_id,
                            &theme.colors,
                            range_path.field("highColor"),
                        )?;
                        ranges.push(DivergingFootballFieldRangeInput {
                            label: range.label,
                            low: range.low,
                            high: range.high,
                            midpoint: range.midpoint,
                            low_color,
                            high_color,
                        });
                    }
                    let low_color = resolve_optional_color(
                        low_color.as_ref(),
                        theme_id,
                        &theme.colors,
                        spec_path.field("lowColor"),
                    )?;
                    let high_color = resolve_optional_color(
                        high_color.as_ref(),
                        theme_id,
                        &theme.colors,
                        spec_path.field("highColor"),
                    )?;
                    FootballFieldMode::Diverging {
                        ranges,
                        low_color,
                        high_color,
                        low_label,
                        high_label,
                    }
                }
            };
            let midpoint_color = resolve_optional_color(
                ff.midpoint_color.as_ref(),
                theme_id,
                &theme.colors,
                spec_path.field("midpointColor"),
            )?;
            let marks =
                bind_chart_marks(ff.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::FootballField(FootballFieldInput {
                style: ff.style,
                mode,
                midpoint_color,
                midpoint_label: ff.midpoint_label,
                axis_label: ff.axis_label,
                value_fmt: ff.value_fmt,
                x_lim: ff.x_lim,
                domain_mode: ff.domain_mode,
                show_values: ff.show_values,
                legend_loc: ff.legend_loc,
                legend_ncol: ff.legend_ncol,
                chrome: ff.chrome,
                marks,
            })
        }
        ValidatedChartSpec::Scatter(sc) => {
            let series_path = spec_path.field("series");
            let mut series = Vec::with_capacity(sc.series.len());
            for (idx, s) in sc.series.into_iter().enumerate() {
                let color = resolve_optional_color(
                    s.color.as_ref(),
                    theme_id,
                    &theme.colors,
                    series_path.index(idx).field("color"),
                )?;
                let points = s
                    .points
                    .into_iter()
                    .map(|pt| ScatterPointInput {
                        x: pt.x,
                        y: pt.y,
                        label: pt.label,
                    })
                    .collect();
                series.push(ScatterSeriesInput {
                    name: s.name,
                    points,
                    color,
                    shape: s.shape,
                });
            }
            let marks =
                bind_xy_chart_marks(sc.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::Scatter(ScatterInput {
                series,
                x_axis_label: sc.x_axis_label,
                y_axis_label: sc.y_axis_label,
                x_value_fmt: sc.x_value_fmt,
                y_value_fmt: sc.y_value_fmt,
                x_lim: sc.x_lim,
                y_lim: sc.y_lim,
                x_domain_mode: sc.x_domain_mode,
                y_domain_mode: sc.y_domain_mode,
                x_scale: sc.x_scale,
                y_scale: sc.y_scale,
                legend_loc: sc.legend_loc,
                legend_ncol: sc.legend_ncol,
                chrome: sc.chrome,
                marks,
            })
        }
        ValidatedChartSpec::Bubble(bb) => {
            let series_path = spec_path.field("series");
            let mut series = Vec::with_capacity(bb.series.len());
            for (idx, s) in bb.series.into_iter().enumerate() {
                let color = resolve_optional_color(
                    s.color.as_ref(),
                    theme_id,
                    &theme.colors,
                    series_path.index(idx).field("color"),
                )?;
                let points = s
                    .points
                    .into_iter()
                    .map(|pt| BubblePointInput {
                        x: pt.x,
                        y: pt.y,
                        size: pt.size,
                        label: pt.label,
                    })
                    .collect();
                series.push(BubbleSeriesInput {
                    name: s.name,
                    points,
                    color,
                });
            }
            let marks =
                bind_xy_chart_marks(bb.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::Bubble(BubbleInput {
                series,
                x_axis_label: bb.x_axis_label,
                y_axis_label: bb.y_axis_label,
                x_value_fmt: bb.x_value_fmt,
                y_value_fmt: bb.y_value_fmt,
                x_lim: bb.x_lim,
                y_lim: bb.y_lim,
                x_domain_mode: bb.x_domain_mode,
                y_domain_mode: bb.y_domain_mode,
                x_scale: bb.x_scale,
                y_scale: bb.y_scale,
                size_label: bb.size_label,
                size_fmt: bb.size_fmt,
                size_max: bb.size_max,
                size_legend_loc: bb.size_legend_loc,
                size_legend_style: bb.size_legend_style,
                fill_opacity: bb.fill_opacity,
                legend_loc: bb.legend_loc,
                legend_ncol: bb.legend_ncol,
                chrome: bb.chrome,
                marks,
            })
        }
        ValidatedChartSpec::XyLines(xl) => {
            let series_path = spec_path.field("series");
            let mut series = Vec::with_capacity(xl.series.len());
            for (idx, s) in xl.series.into_iter().enumerate() {
                let color = resolve_optional_color(
                    s.color.as_ref(),
                    theme_id,
                    &theme.colors,
                    series_path.index(idx).field("color"),
                )?;
                let points = s
                    .points
                    .into_iter()
                    .map(|pt| XyLinePointInput { x: pt.x, y: pt.y })
                    .collect();
                series.push(XyLineSeriesInput {
                    name: s.name,
                    points,
                    color,
                    line_style: s.line_style,
                    marker: s.marker,
                    emphasis: s.emphasis,
                    marker_placement: s.marker_placement,
                });
            }
            let marks =
                bind_xy_chart_marks(xl.marks, theme_id, &theme.colors, spec_path.field("marks"))?;
            ChartRenderSpec::XyLines(XyLinesInput {
                series,
                x_axis_label: xl.x_axis_label,
                y_axis_label: xl.y_axis_label,
                x_value_fmt: xl.x_value_fmt,
                y_value_fmt: xl.y_value_fmt,
                x_lim: xl.x_lim,
                y_lim: xl.y_lim,
                x_domain_mode: xl.x_domain_mode,
                y_domain_mode: xl.y_domain_mode,
                x_scale: xl.x_scale,
                y_scale: xl.y_scale,
                interpolation: xl.interpolation,
                end_labels: xl.end_labels,
                legend_loc: xl.legend_loc,
                legend_ncol: xl.legend_ncol,
                chrome: xl.chrome,
                marks,
            })
        }
        ValidatedChartSpec::Pie(pie) => {
            let slices = bind_pie_slices(
                pie.slices,
                theme_id,
                &theme.colors,
                spec_path.field("slices"),
            )?;
            ChartRenderSpec::Pie(PieInput {
                slices,
                value_fmt: pie.value_fmt,
                percent_fmt: pie.percent_fmt,
                slice_labels: pie.slice_labels,
                label_placement: pie.label_placement,
                legend_loc: pie.legend_loc,
                legend_ncol: pie.legend_ncol,
            })
        }
        ValidatedChartSpec::Donut(donut) => {
            let slices = bind_pie_slices(
                donut.slices,
                theme_id,
                &theme.colors,
                spec_path.field("slices"),
            )?;
            ChartRenderSpec::Donut(DonutInput {
                slices,
                inner_radius_ratio: donut.inner_radius_ratio,
                center_value: donut.center_value,
                center_label: donut.center_label,
                value_fmt: donut.value_fmt,
                percent_fmt: donut.percent_fmt,
                slice_labels: donut.slice_labels,
                label_placement: donut.label_placement,
                legend_loc: donut.legend_loc,
                legend_ncol: donut.legend_ncol,
            })
        }
        ValidatedChartSpec::Sankey(sankey) => {
            let stages_path = spec_path.field("stages");
            let mut stages = Vec::with_capacity(sankey.stages.len());
            for (s_idx, stage) in sankey.stages.into_iter().enumerate() {
                let stage_path = stages_path.index(s_idx);
                let nodes_path = stage_path.field("nodes");
                let mut nodes = Vec::with_capacity(stage.nodes.len());
                for (n_idx, node) in stage.nodes.into_iter().enumerate() {
                    let color = resolve_optional_color(
                        node.color.as_ref(),
                        theme_id,
                        &theme.colors,
                        nodes_path.index(n_idx).field("color"),
                    )?;
                    nodes.push(SankeyNodeInput {
                        id: node.id,
                        label: node.label,
                        color,
                        value: node.value,
                    });
                }
                stages.push(SankeyStageInput {
                    label: stage.label,
                    nodes,
                });
            }

            let links_path = spec_path.field("links");
            let mut links = Vec::with_capacity(sankey.links.len());
            for (l_idx, link) in sankey.links.into_iter().enumerate() {
                let color = resolve_optional_color(
                    link.color.as_ref(),
                    theme_id,
                    &theme.colors,
                    links_path.index(l_idx).field("color"),
                )?;
                links.push(SankeyLinkInput {
                    source: link.source,
                    target: link.target,
                    value: link.value,
                    color,
                });
            }

            ChartRenderSpec::Sankey(SankeyInput {
                stages,
                links,
                value_fmt: sankey.value_fmt,
                percent_fmt: sankey.percent_fmt,
                node_labels: sankey.node_labels,
                link_color_mode: sankey.link_color_mode,
                fill_opacity: sankey.fill_opacity,
            })
        }
        ValidatedChartSpec::Treemap(tm) => {
            let items =
                bind_treemap_items(tm.items, theme_id, &theme.colors, spec_path.field("items"))?;
            ChartRenderSpec::Treemap(TreemapInput {
                items,
                sort: tm.sort,
                value_fmt: tm.value_fmt,
                percent_fmt: tm.percent_fmt,
                tile_labels: tm.tile_labels,
                legend_loc: tm.legend_loc,
                legend_ncol: tm.legend_ncol,
            })
        }
        ValidatedChartSpec::GroupedTreemap(gtm) => {
            let groups_path = spec_path.field("groups");
            let mut groups = Vec::with_capacity(gtm.groups.len());
            for (g_idx, group) in gtm.groups.into_iter().enumerate() {
                let group_path = groups_path.index(g_idx);
                let items = bind_treemap_items(
                    group.items,
                    theme_id,
                    &theme.colors,
                    group_path.field("items"),
                )?;
                let color = resolve_optional_color(
                    group.color.as_ref(),
                    theme_id,
                    &theme.colors,
                    group_path.field("color"),
                )?;
                groups.push(TreemapGroupInput {
                    label: group.label,
                    items,
                    color,
                });
            }
            ChartRenderSpec::GroupedTreemap(GroupedTreemapInput {
                groups,
                tiling: gtm.tiling,
                sort: gtm.sort,
                value_fmt: gtm.value_fmt,
                percent_fmt: gtm.percent_fmt,
                tile_labels: gtm.tile_labels,
                tile_percent_base: gtm.tile_percent_base,
                group_labels: gtm.group_labels,
                show_group_totals: gtm.show_group_totals,
                legend_loc: gtm.legend_loc,
                legend_ncol: gtm.legend_ncol,
            })
        }
    };

    Ok(BoundChart {
        theme: Arc::clone(chart_theme),
        spec,
    })
}

fn bind_treemap_items(
    items: Vec<ValidatedTreemapItem>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    items_path: PathNode<'_>,
) -> Result<Vec<TreemapItemInput>, F10Error> {
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.into_iter().enumerate() {
        let color = resolve_optional_color(
            item.color.as_ref(),
            theme_id,
            colors,
            items_path.index(idx).field("color"),
        )?;
        out.push(TreemapItemInput {
            label: item.label,
            value: item.value,
            color,
        });
    }
    Ok(out)
}

fn bind_pie_slices(
    slices: Vec<ValidatedPieSlice>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    slices_path: PathNode<'_>,
) -> Result<Vec<PieSliceInput>, F10Error> {
    let mut out = Vec::with_capacity(slices.len());
    for (idx, slice) in slices.into_iter().enumerate() {
        let color = resolve_optional_color(
            slice.color.as_ref(),
            theme_id,
            colors,
            slices_path.index(idx).field("color"),
        )?;
        out.push(PieSliceInput {
            label: slice.label,
            value: slice.value,
            color,
        });
    }
    Ok(out)
}

fn bind_area_series(
    series: Vec<ValidatedAreaSeries>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    series_path: PathNode<'_>,
) -> Result<Vec<AreaSeriesInput>, F10Error> {
    let mut out = Vec::with_capacity(series.len());
    for (idx, s) in series.into_iter().enumerate() {
        let s_path = series_path.index(idx);
        let color =
            resolve_optional_color(s.color.as_ref(), theme_id, colors, s_path.field("color"))?;
        out.push(AreaSeriesInput {
            name: s.name,
            values: s.values,
            color,
        });
    }
    Ok(out)
}

fn bind_bar_series(
    series: Vec<ValidatedBarSeries>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    series_path: PathNode<'_>,
) -> Result<Vec<BarSeriesInput>, F10Error> {
    let mut out = Vec::with_capacity(series.len());
    for (idx, s) in series.into_iter().enumerate() {
        let s_path = series_path.index(idx);
        let color =
            resolve_optional_color(s.color.as_ref(), theme_id, colors, s_path.field("color"))?;
        out.push(BarSeriesInput {
            name: s.name,
            values: s.values,
            color,
            value_labels: s.value_labels,
        });
    }
    Ok(out)
}

fn bind_chart_marks(
    marks: Vec<ValidatedChartMark>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    marks_path: PathNode<'_>,
) -> Result<Vec<ChartMark>, F10Error> {
    let mut out = Vec::with_capacity(marks.len());
    for (idx, mark) in marks.into_iter().enumerate() {
        let mark_path = marks_path.index(idx);
        match mark {
            ValidatedChartMark::ReferenceLine(rl) => {
                let color = resolve_optional_color(
                    rl.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                out.push(ChartMark::ReferenceLine(ReferenceLineMark {
                    value: rl.value,
                    label: rl.label,
                    label_placement: rl.label_placement,
                    color,
                    line_style: rl.line_style,
                }));
            }
            ValidatedChartMark::CategoryLine(cl) => {
                let color = resolve_optional_color(
                    cl.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                out.push(ChartMark::CategoryLine(CategoryLineMark {
                    category_index: cl.category_index,
                    position: cl.position,
                    label: cl.label,
                    label_placement: cl.label_placement,
                    color,
                    line_style: cl.line_style,
                }));
            }
            ValidatedChartMark::Band(band) => {
                let color = resolve_optional_color(
                    band.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                let span = match band.span {
                    ValidatedBandSpan::Value { start, end } => BandSpan::Value { start, end },
                    ValidatedBandSpan::Category {
                        start_index,
                        end_index,
                    } => BandSpan::Category {
                        start_index,
                        end_index,
                    },
                };
                out.push(ChartMark::Band(BandMark {
                    span,
                    label: band.label,
                    label_placement: band.label_placement,
                    color,
                    opacity: band.opacity,
                    edge_style: band.edge_style,
                }));
            }
            ValidatedChartMark::PointMarker(pm) => {
                let color = resolve_optional_color(
                    pm.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                out.push(ChartMark::PointMarker(PointMarkerMark {
                    category_index: pm.category_index,
                    value: pm.value,
                    shape: pm.shape,
                    label: pm.label,
                    label_placement: pm.label_placement,
                    color,
                }));
            }
            ValidatedChartMark::Callout(co) => {
                let color = resolve_optional_color(
                    co.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                out.push(ChartMark::Callout(CalloutMark {
                    category_index: co.category_index,
                    value: co.value,
                    text: co.text,
                    color,
                    style: co.style,
                    leader_style: co.leader_style,
                    pointer: co.pointer,
                }));
            }
            ValidatedChartMark::GrowthArrow(ga) => {
                let color = resolve_optional_color(
                    ga.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                out.push(ChartMark::GrowthArrow(GrowthArrowMark {
                    start_index: ga.start_index,
                    end_index: ga.end_index,
                    start_series_index: ga.start_series_index,
                    end_series_index: ga.end_series_index,
                    start_value: ga.start_value,
                    end_value: ga.end_value,
                    label: ga.label,
                    color,
                    style: ga.style,
                }));
            }
            ValidatedChartMark::LineOverlay(lo) => {
                let color = resolve_optional_color(
                    lo.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                let axis = match lo.axis {
                    ValidatedLineOverlayAxis::Primary => LineOverlayAxis::Primary,
                    ValidatedLineOverlayAxis::Secondary {
                        axis_label,
                        value_fmt,
                        y_lim,
                        domain_mode,
                    } => LineOverlayAxis::Secondary {
                        axis_label,
                        value_fmt,
                        y_lim,
                        domain_mode,
                    },
                };
                out.push(ChartMark::LineOverlay(LineOverlayMark {
                    values: lo.values,
                    axis,
                    label: lo.label,
                    color,
                    line_style: lo.line_style,
                    marker: lo.marker,
                    emphasis: lo.emphasis,
                    marker_placement: lo.marker_placement,
                    interpolation: lo.interpolation,
                    show_values: lo.show_values,
                }));
            }
        }
    }
    Ok(out)
}

fn bind_xy_chart_marks(
    marks: Vec<ValidatedXyChartMark>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    marks_path: PathNode<'_>,
) -> Result<Vec<XyChartMark>, F10Error> {
    let mut out = Vec::with_capacity(marks.len());
    for (idx, mark) in marks.into_iter().enumerate() {
        let mark_path = marks_path.index(idx);
        match mark {
            ValidatedXyChartMark::ReferenceLine(rl) => {
                let color = resolve_optional_color(
                    rl.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                out.push(XyChartMark::ReferenceLine(XyReferenceLineMark {
                    axis: rl.axis,
                    value: rl.value,
                    label: rl.label,
                    label_placement: rl.label_placement,
                    color,
                    line_style: rl.line_style,
                }));
            }
            ValidatedXyChartMark::Band(band) => {
                let color = resolve_optional_color(
                    band.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                let span = match band.span {
                    ValidatedXyBandSpan::X { start, end } => XyBandSpan::X { start, end },
                    ValidatedXyBandSpan::Y { start, end } => XyBandSpan::Y { start, end },
                };
                out.push(XyChartMark::Band(XyBandMark {
                    span,
                    label: band.label,
                    label_placement: band.label_placement,
                    color,
                    opacity: band.opacity,
                    edge_style: band.edge_style,
                }));
            }
            ValidatedXyChartMark::PointMarker(pm) => {
                let color = resolve_optional_color(
                    pm.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                out.push(XyChartMark::PointMarker(XyPointMarkerMark {
                    x: pm.x,
                    y: pm.y,
                    shape: pm.shape,
                    label: pm.label,
                    label_placement: pm.label_placement,
                    color,
                }));
            }
            ValidatedXyChartMark::Callout(co) => {
                let color = resolve_optional_color(
                    co.color.as_ref(),
                    theme_id,
                    colors,
                    mark_path.field("color"),
                )?;
                out.push(XyChartMark::Callout(XyCalloutMark {
                    x: co.x,
                    y: co.y,
                    text: co.text,
                    color,
                    style: co.style,
                    leader_style: co.leader_style,
                    pointer: co.pointer,
                }));
            }
        }
    }
    Ok(out)
}
