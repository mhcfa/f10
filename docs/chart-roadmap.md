# Chart Expansion Roadmap

Purpose: Track incremental chart presets and overlay marks for `f10` from `f12` parity through beyond-`f12` chart families.

Status: Planning checklist (sequential SDD specs). Execute one draft spec per row in `docs/specs/drafts/`, fold completed contracts into `docs/architecture.md` and `ts/skills/f10-reporting/`, and delete this file once finished.

## Baseline (shipped)

- Presets (8): `timelineBars`, `stackedTimelineBars`, `groupedBars`, `varianceBridge`, `multiScenarioLines`, `horizontalBars`, `groupedHorizontalBars`, `footballField`.
- Marks (4): `referenceLine` (orientation-aware value-axis line — horizontal on vertical charts, vertical on horizontal charts — with shared 1D label breaking, 4-slot inline label, and `labelPlacement: "inline" | "legend"`), `band` (nested tagged `BandSpanSpec` `value { start, end }` / `category { startIndex, endIndex }`, alpha-scaled fill defaulting to `opacity: 0.12` & `referenceLineColor` prepended behind series inside `ClipRect`, optional `0.75pt`/`0.5pt` boundary `edgeStyle` lines omitting clamped endpoints, unified `BandStripOrientation` wide/thin inline labels or `LegendSwatch::Band` legend entry), `pointMarker` (`(categoryIndex, value)` transposed on horizontal charts, all 6 `ChartMarkerShape`s defaulting to `diamond` at `3.5pt`/`2.75pt` + `0.75pt` solid `markerHaloColor`, obstacle augmentation before inline labels/callouts, 8-slot inline labels or `LegendSwatch::Marker` legend entry), `callout` (orientation-aware `(category, value)` / `(value, category)` anchor).
- Existing reusable primitives:
  - `ChartOrientation::Horizontal` in `crates/f10-core/src/charts/cartesian.rs` (Y band scale, X linear scale, margins incl. `left_pad` and `.max(right_pad)` horizontal `margin_right`, axes, gridlines, forecast zone).
  - `LegendSwatch::Band`, `LegendSwatch::Line`, and `LegendSwatch::Marker { shape, stroke }` (`8.0pt` swatch width, `3.0pt` radius, `0.75pt` stroke) in `crates/f10-core/src/charts/cartesian.rs`.
  - All 6 `ChartMarkerShape` variants (`circle`, `triangleUp`, `square`, `diamond`, `triangleDown`, `plus`) and `BarSeriesSpec` in `crates/f10-core/src/spec/chart.rs`.
  - `format_signed_delta` in `crates/f10-core/src/format.rs`.
  - `PathCommand::CubicTo`, `Polygon`, `Circle`, `ClipRect`, and `Rgba` alpha fills in `crates/f10-core/src/charts/scene.rs` and `crates/f10-core/src/compiler/emit/chart.rs`.
  - Horizontal axis-label placement above plot box (secondary right axis needs no rotated `ChartText`).
  - Shared internal helpers: `charts/bars.rs` (`VerticalPlotBounds::emit_bar_rect` & `HorizontalPlotBounds::emit_bar_rect` (`-> Result<Option<Aabb>, ChartError>`), `bar_label_gap_pt`, `premeasure_explicit_ylim_labels` with per-entry `PremeasureLabelEntry { text, placement, weight }`, `premeasure_horizontal_bar_labels`, `TOTAL_LABEL_WEIGHT`, `compute_bar_label_headroom`, `emit_vertical_bar_label`, `emit_horizontal_bar_label`, `prepare_single_series_values`, `prepare_bar_series`, `compute_cluster_slot_layout`), `charts/scales.rs` (`BandScale::slot_end`, `validate_chart_text`, `validate_optional_chart_text`), `charts/cartesian.rs` (`validate_optional_category_index`), split `charts/marks/` submodules (`mod.rs`, `geom.rs`, `scoring.rs`, `collision.rs`, `render.rs`; `DEFAULT_BAND_OPACITY`, `DEFAULT_POINT_MARKER_SHAPE`, `scale_rgba_alpha`, `default_mark_accent_color`, `collect_mark_legend_entries`, `PresetLegendDefault`, `resolve_chart_legend`, `finalize_overlay_marks_and_collisions`, `mark_label_boxes`, `BandStripOrientation`, `place_scored_inline_label`, shared `break_reference_line_intervals`, `ref_line_stroke_width_pt`, `compute_hard_overlap_area`), `compiler/ingest/chart.rs` (`validate_explicit_lim`, `validate_zero_anchored_bar_limits`, `validate_single_series_values`, `validate_category_index`, `validate_mark_slot_index`, `validate_mark_label_and_placement`, reusing `pub(super) validate_unit_interval`), dedicated `compiler/bind/chart.rs`, `positiveColor`/`negativeColor`/`mutedBarColor` in `ChartThemeSpec`, shared TS chart normalizers + exhaustive `WalkContext` (`bandSpanObj`) in `ts/src/{validate,builders,shorthands}.ts`, and split `charts/tests/*.rs` + `compiler/*/tests/charts.rs` submodules.
  - JSON-string WASM boundary (`f10-wasm` requires rebuild only, no new facade methods).

## Shared design defaults (recommended)

Confirm or adjust per spec before implementation.

| Topic | Recommendation | Rationale |
| :--- | :--- | :--- |
| `Theme.chart` color slots | Shipped **required** `positiveColor`, `negativeColor`, and `mutedBarColor` in `C02` on `ChartThemeSpec`; keep per-spec `ColorSpec` overrides optional | Preserves strict complete-theme contract (`v0.1.0`, zero hidden Rust defaults); avoids dark-mode highlight inversion (`series3` is brighter than `series1` in `consulting-*-dark.json`, so consulting maps `mutedBarColor: "series5"`). |
| Single vs. grouped horizontal bars | Separate flat `ChartSpec` variants: `horizontalBars` and `groupedHorizontalBars` | Mirrors `timelineBars` + `groupedBars`; eliminates untagged `values` XOR `series` cross-field rules; shares internal horizontal bar helpers. |
| Category references | Keep canonical `0`-based `u32` indices in Rust IR | Matches `forecastStart` and `categoryIndex`; zero `string \| number` unions in core IR. Optional label-to-index lookup belongs in `ts/src/builders.ts`. |
| Mark axis modeling | Orientation-neutral typed shapes (`value` vs `category`), no `axis: "auto" \| "x" \| "y"` | Avoids forcing callers to swap `x`/`y` on horizontal charts; keeps `f64` value fields disjoint from `u32` index fields for strict serde and `ts/src/validate.ts`. |
| Bar geometry & clipping | `radius = 0pt` across all bar presets; omit `0.0` / quantized zero-size bars; clip inside `ClipRect { rect: plot_box }` with exact `ChartClipState::Clipped` | Matches `timelineBars`, `stackedTimelineBars`, `groupedBars`, and `varianceBridge`; preserves crisp print geometry and zero-seam stacking. |
| Horizontal axis limits | `xLim: AxisLimitsSpec` (`{ min, max }`), TS `[min, max]` shorthand | Mirrors `yLim` on vertical presets. |
| `lineOverlay` values | Sparse `Vec<Option<f64>>` (`>= 1` finite non-null point) | Matches `LineSeriesSpec`; reuses polyline segmentation and `f64` vertical slab clipping from `multi_scenario_lines.rs`. |
| Inside-label contrast (`footballField`) | Pick higher relative-luminance contrast between theme `labelColor` and `markerHaloColor` | Light- and dark-theme safe; avoids hardcoded `#FFFFFF`. |
| Metrics & diagnostics | Measure all labels/margins via `FontMeasurer` (`'tnum' 1`); keep `premeasured_missing_glyphs` parity under `CHART_TOO_SMALL`; Pass 1 `f64` overflow checks; `CHART_LABEL_COLLISION` checks | Eliminates static width tables and silent `Math.max(...)` clamps; single source of truth across audit and PDF emit. |
| Outer chrome | No `title` in `ChartSpec` and no `titleSize` in `ChartThemeSpec` | Outer titles, subtitles, and sources compose via `text` nodes / `exhibit(...)`. |

## Planned specs

### Phase 1 — `f12` preset parity

| ID | Status | Scope | Notes / prerequisites |
| :--- | :--- | :--- | :--- |
| **C01** | `done` | `groupedBars` | Vertical clustered multi-series bars (`BarSeriesSpec`, `showValues`, `yLim`, value labels + collision checks). Zero theme or frame changes. |
| **C02** | `done` | `varianceBridge` | Vertical waterfall over typed `steps: [{ label, kind: "total" \| "delta", value }]` (`bridgeTotal` / `bridgeDelta`, shared `accumulate_bridge_steps` with Pass 1 cumulative `f64` overflow check attributed to `...steps[i].value`, `0.5pt` dotted `axisColor` step connectors registered in `SeriesObstacles.segments`, `format_number`/`format_signed_delta` labels at weights `600`/`500`, opt-in filtered `[Total, Positive, Negative]` legend defaulting to `none`). Bundled required `positiveColor`, `negativeColor`, and `mutedBarColor` into `ChartThemeSpec`. |
| **C03** | `done` | Horizontal marks + `horizontalBars` & `groupedHorizontalBars` | Generalized `crates/f10-core/src/charts/marks/render.rs` (`referenceLine` vertical line + shared 1D gap breaking + `TopRight -> TopLeft -> BottomRight -> BottomLeft` slots; `callout` transposed `(value, category)` anchor), added `CartesianFrameSpec.left_pad` + `.max(right_pad)` horizontal `margin_right`, and shipped `horizontalBars` (`highlightIndex`, `barColor`/`highlightColor`, explicit-only `[highlightLabel, barLabel]` legend, reusing `mutedBarColor`) and `groupedHorizontalBars` (`BarSeriesSpec`, `band_padding = 0.26`, `inner_fill_ratio = 0.88`, `xLim`, always-pre-measured `FontMeasurer` `left_pad`/`right_pad` with zero `12%` headroom). |
| **C04** | `done` | `footballField` | Horizontal floating range bars over row-oriented `ranges: [{ label, low, high, midpoint?, color? }]` (`footballFieldRange`, `low <= high`, optional `midpoint` diamond within `[low, high]` capped to bar height, `1.5pt`/`1.25pt` solid vertical point-range tick + single label for `low == high`, default `autoFit` / optional `zeroAnchored` domain, zero `12%` headroom via `FontMeasurer` `left_pad`/`right_pad`, `xLim`, 4-combo outside-first inside-flip endpoint scoring avoiding vertical `referenceLine` bands `0.5 * ref_stroke_w + 1.5pt` and hard obstacles, WCAG 2.1 sRGB alpha-composited contrast `labelColor` vs `markerHaloColor`, explicit-only `[rangeLabel, midpointLabel]` legend adding `LegendSwatch::Marker`). |

### Phase 2 — `f12` overlay mark parity

| ID | Status | Scope | Notes / prerequisites |
| :--- | :--- | :--- | :--- |
| **C05** | `done` | `band`, `pointMarker` & `referenceLine` legend support | Added shared `MarkLabelPlacement` (`"inline" \| "legend"`, default `"inline"`, rejected when set without `label`), `resolve_chart_legend` (`ShowWhenNonEmpty` vs `SuppressByDefault` marks-only `Top` auto-legend across all 8 presets feeding `solve_plot_box`, `MISSING_GLYPH` parity under `CHART_TOO_SMALL`), `BandScale::slot_end`, `band` (nested tagged `BandSpanSpec` `value { start, end }` / `category { startIndex, endIndex }`, `DEFAULT_BAND_OPACITY = 0.12` multiplying `color.a`, default `referenceLineColor`, prepended behind series inside `ClipRect`, optional `0.75pt`/`0.5pt` boundary `edgeStyle` lines omitting clamped endpoints & deduplicating quantized `Pt`, pre-map clamping incl. `[-1e308, 1e308]`, `BandStripOrientation` wide/thin inline labels, `LegendSwatch::Band`), `pointMarker` (`categoryIndex`, `value`, 6 `ChartMarkerShape`s default `diamond`, `3.5pt`/`2.75pt` + `0.75pt` halo, augmented `SeriesObstacles`, 8-slot inline labels, `LegendSwatch::Marker`), `referenceLine.labelPlacement` (`LegendSwatch::Line`), unified `mark_label_boxes` collisions, and TS `valueBand`/`categoryBand`/`pointMarker` + extended `referenceLine` + `bandSpanObj` `WalkContext`. `categoryLine` deferred. |
| **C06** | `next` | `growthArrow` | Stepped CAGR/delta bracket between `startIndex` and `endIndex` with obstacle-scored bridge coordinate, arrowhead `Polygon`, and pill label (`calloutFill` + border); supports vertical and horizontal orientations. |
| **C07** | `planned` | `lineOverlay` & secondary right Y-axis | Extend `CartesianFrameSpec` and `solve_plot_box` with an optional single secondary right-hand `LinearScale`, horizontal right-aligned axis label, and ticks (vertical charts only; Pass 1 rejects secondary overlay on horizontal charts and rejects `> 1` secondary overlay). Sparse `Option<f64>` values, markers, optional value labels, legend entry. |

### Phase 3 — Beyond `f12` (scoped when reached)

| ID | Status | Scope | Notes / prerequisites |
| :--- | :--- | :--- | :--- |
| **C08** | `backlog` | `scatter` & `bubble` | Dual-`LinearScale` numeric-X / numeric-Y Cartesian frame (reuses `LinearScale`, `solve_value_domain`, `FontMeasurer` margin solving, legends); numeric `(x, y)` mark anchors; optional `size` channel + bubble scale legend. |
| **C09** | `backlog` | `pie` & `donut` | Polar/non-Cartesian layout using `PathCommand::CubicTo` arcs, optional `innerRadiusRatio` for donut, `minPlotSize` `CHART_TOO_SMALL`, direct/callout slice labels with `CHART_LABEL_COLLISION`, legend. |

Unscheduled candidates: `stackedHorizontalBars`, `area` / `stackedArea`, `lollipop` / `dumbbell`, `bullet`.

## Standard touchpoints per spec

1. Rust IR & compiler: `crates/f10-core/src/spec/chart.rs`, `spec/mod.rs`, `charts/`, `compiler/ingest/chart.rs`, `compiler/bind/chart.rs` (plus `compiled/markdown.rs` only if output format changes).
2. WASM build: rebuild `dist/wasm/` via `pnpm build:wasm` (`crates/f10-wasm` unchanged).
3. TS SDK: `ts/src/{spec,validate,builders,index}.ts` (plus `ts/src/theme.ts`, `presets/consulting/src/themes.ts` [`CHART_THEME_KEYS` / `parseChartTheme`], `presets/consulting/src/themes/*.json`, and `examples/meridian-grid/tearsheet-letter.ts` when `ChartThemeSpec` changes).
4. Verification: Rust + TS unit and WASM E2E tests per `AGENTS.md` verification suite.
5. Durable docs: fold into `docs/architecture.md` and `ts/skills/f10-reporting/` (`SKILL.md`, `references/tables-and-charts.md`, `references/themes-assets-and-runtime.md`, `references/diagnostics-and-cli.md`, `references/preset-consulting.md`), then update row status in this file.
