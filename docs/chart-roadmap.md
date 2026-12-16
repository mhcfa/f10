# Chart expansion roadmap

Track remaining incremental chart presets and overlay marks for `f10`. Execute one draft spec per row in `docs/specs/drafts/`, fold completed changes into `docs/architecture.md` (high-level catalog/contract only) and `ts/skills/f10-reporting/`, then delete this file once finished.

## Shipped baseline

- **Presets (13):** `timelineBars`, `stackedTimelineBars`, `groupedBars`, `varianceBridge`, `multiScenarioLines`, `horizontalBars`, `groupedHorizontalBars`, `stackedHorizontalBars`, `footballField`, `scatter`, `bubble`, `pie`, `donut`.
- **Marks (6 categorical + 4 XY):** categorical `ChartMarkSpec` (`referenceLine`, `band`, `pointMarker`, `growthArrow`, `callout`, vertical-only `lineOverlay` with `primary` + `0..=1` `secondary` right Y-axis) and dual-numeric `XyChartMarkSpec` (`referenceLine` `x`/`y`, `band` `x`/`y`, `pointMarker`, `callout`). Polar presets (`pie`, `donut`) omit `marks`.
- **Reusable core pieces:** shared legend/spacing/too-small module (`crates/f10-core/src/charts/legend.rs`), vertical/horizontal and dual-linear XY Cartesian frames + optional right-hand `SecondaryValueAxisSpec` + 1:1 inline bubble size legend (`crates/f10-core/src/charts/cartesian/`), polar engine (`crates/f10-core/src/charts/polar/`), shared `PlotCanvas` overlay mark pipeline (`charts/marks/`), 6 optically balanced `ChartMarkerShape` variants (`MARKER_SHAPE_CYCLE`), `ValueFormatSpec` (`format.rs`), and `PathCommand::CubicTo` / `Polygon` / `Circle` / `ClipRect` primitives (`charts/scene.rs`).

## Shared design defaults

Confirm or adjust per spec before implementation.

| Topic | Default | Rationale |
| :--- | :--- | :--- |
| `Theme.chart` color slots | Complete required theme tokens (`positiveColor`, `negativeColor`, `mutedBarColor` shipped); optional per-spec `ColorSpec` overrides | Preserves strict complete-theme contract with zero hidden Rust defaults and dark-mode safety. |
| Preset variants | Separate flat `ChartSpec` variants rather than mutually exclusive union fields | Eliminates cross-field ambiguity in serde and TS validation; shares internal helpers. |
| Category references | Canonical `0`-based `u32` indices in Rust IR | Avoids `string \| number` unions in core IR; label-to-index lookup belongs in TS builders if needed. |
| Mark axis modeling | Orientation-neutral typed shapes (`value` vs. `category`), no `axis: "auto" \| "x" \| "y"` | Keeps `f64` value fields disjoint from `u32` index fields across vertical and horizontal charts. |
| Bar geometry & clipping | `radius = 0pt`; omit `0.0` / quantized zero-size bars; clip inside `ClipRect` with `ChartClipState::Clipped` | Crisp print geometry and zero-seam stacking. |
| Axis limits | `yLim` / `xLim` `AxisLimitsSpec` (`{ min, max }`), TS `[min, max]` shorthand | Uniform across vertical and horizontal presets. |
| Sparse line values | `Vec<Option<f64>>` with `>= 1` finite non-null point | Reuses polyline segmentation and vertical slab clipping from `multi_scenario_lines/`. |
| Label contrast | Relative-luminance contrast between `labelColor` and `markerHaloColor` (`charts/theme.rs`) | Light- and dark-theme safe without hardcoded `#FFFFFF`. |
| Metrics & diagnostics | Measure all labels/margins via `FontMeasurer` (`'tnum' 1`); keep `MISSING_GLYPH` parity under `CHART_TOO_SMALL`; Pass 1 `f64` overflow checks; emit `CHART_LABEL_COLLISION` | Single source of truth across audit and PDF emit. |
| Outer chrome | No `title` in `ChartSpec` or `titleSize` in `ChartThemeSpec` | Titles, subtitles, and sources compose via `text` / `exhibit`. |

## Status & backlog

### Completed

| ID | Status | Scope |
| :--- | :--- | :--- |
| **C01** | `done` | `groupedBars` |
| **C02** | `done` | `varianceBridge` (+ `positiveColor`, `negativeColor`, `mutedBarColor` theme slots) |
| **C03** | `done` | Horizontal marks, `horizontalBars` & `groupedHorizontalBars` |
| **C04** | `done` | `footballField` |
| **C05** | `done` | `band`, `pointMarker` & `referenceLine` legend support (`categoryLine` deferred) |
| **C06** | `done` | `growthArrow` |
| **C07** | `done` | `lineOverlay` & secondary right Y-axis |
| **C08** | `done` | `scatter` & `bubble` (dual-`LinearScale` XY frame, `XyChartMarkSpec`, zero-anchored sqrt area scaling + 1:1 inline size legend) |
| **C09** | `done` | `stackedHorizontalBars` & symmetric `segmentLabels` (`"none" \| "fit"` inside-segment labels on `stackedHorizontalBars` and `stackedTimelineBars`) |
| **C10** | `done` | `pie` & `donut` (shared `charts/legend.rs` + `charts/polar/` engine, quadrant-split `PathCommand::CubicTo` arcs, 100% single-slice `Circle`/2-subpath annulus, `innerRadiusRatio`, WYSIWYG `centerValue`/`centerLabel`, `PieLegendLoc` incl. `right`, inside/outside PAV callouts, PDF & PPTX emission) |

All numbered roadmap presets (`C01`–`C10`) are shipped. Deferred mark: `categoryLine`. Unscheduled candidates: `area` / `stackedArea`, `lollipop` / `dumbbell`, `bullet`.

## Standard touchpoints per spec

1. **Rust IR & compiler:** `crates/f10-core/src/spec/chart.rs`, `spec/mod.rs`, `charts/`, `compiler/ingest/chart/`, `compiler/bind/chart.rs` (plus `compiler/compiled/` only if audit output changes).
2. **WASM:** rebuild `dist/wasm/` via `pnpm run build:wasm` (`crates/f10-wasm` unchanged for JSON-only additions).
3. **TS SDK:** `ts/src/{spec,validate,validate-chart,builders-chart,index}.ts` (plus `ts/src/theme.ts` and examples if `ChartThemeSpec` changes).
4. **Verification:** Rust and TS verification suites per `AGENTS.md`.
5. **Docs:** update catalog/contract in `docs/architecture.md`, update authoring reference in `ts/skills/f10-reporting/`, and update row status here.
