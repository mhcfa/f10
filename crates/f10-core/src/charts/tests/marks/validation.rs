use super::super::{bundled_latin_fonts, pt, sample_theme};
use crate::charts::{
    CalloutMark, ChartError, ChartMark, ChartViewport, ReferenceLineMark, TimelineBarsInput,
    collect_mark_domain_values, render_timeline_bars,
};
use crate::text::TextShaper;

#[test]
fn c05_scenario_2_programmatic_validate_marks_and_domain_values_parity() {
    use crate::charts::marks::{DEFAULT_BAND_OPACITY, scale_rgba_alpha};
    use crate::charts::{
        BandMark, BandSpan, ChartMarkerShape, FootballFieldInput, FootballFieldMode,
        FootballFieldRangeInput, MarkLabelPlacement, PointMarkerMark, VarianceBridgeInput,
        VarianceBridgeStepInput, render_football_field, render_variance_bridge,
    };
    use crate::spec::{BridgeStepKind, Rgba};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    // scale_rgba_alpha check for default opacity & #RRGGBBAA literal.
    assert_eq!(
        scale_rgba_alpha(
            Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 255
            },
            DEFAULT_BAND_OPACITY
        )
        .a,
        31
    );
    assert_eq!(
        scale_rgba_alpha(
            Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 128
            },
            0.5
        )
        .a,
        64
    );
    assert_eq!(
        scale_rgba_alpha(
            Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 200
            },
            0.0
        )
        .a,
        0
    );

    // collect_mark_domain_values: ReferenceLine -> [v], ValueBand -> [s, e], CategoryBand -> [],
    // PointMarker -> [v], Callout -> [v], with -0.0 normalized to +0.0.
    let domain_vals = collect_mark_domain_values(&[
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: -0.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: -0.0,
                end: 42.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 1,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: -0.0,
            shape: Some(ChartMarkerShape::Plus),
            label: None,
            label_placement: None,
            color: None,
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 0,
            value: 99.0,
            text: "Note".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        }),
    ])
    .unwrap();
    assert_eq!(domain_vals, vec![0.0, 0.0, 42.0, 0.0, 99.0]);
    for &idx in &[0, 1, 3] {
        assert_eq!(domain_vals[idx].to_bits(), 0.0_f64.to_bits());
    }

    // Invalid programmatic marks fail fast with ChartError::InvalidInput { field: "marks", .. }.
    let invalid_marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 10.0,
            label: None,
            label_placement: Some(MarkLabelPlacement::Inline),
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 10.0,
            label: None,
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
            line_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 10.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 20.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: f64::NAN,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 2,
                end_index: 0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 2,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 1,
                end_index: 0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: None,
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: Some("   ".to_owned()),
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: Some("A\nB".to_owned()),
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: Some(-0.01),
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: Some(1.01),
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: Some(f32::NAN),
            edge_style: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 2,
            value: 5.0,
            shape: None,
            label: None,
            label_placement: None,
            color: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: f64::INFINITY,
            shape: None,
            label: None,
            label_placement: None,
            color: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 5.0,
            shape: None,
            label: None,
            label_placement: Some(MarkLabelPlacement::Inline),
            color: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 5.0,
            shape: None,
            label: Some("\t".to_owned()),
            label_placement: None,
            color: None,
        }),
    ];

    for bad_mark in invalid_marks {
        let tb = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["A".to_owned(), "B".to_owned()],
            values: vec![10.0, 20.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            value_label_mode: crate::charts::ValueLabelMode::None,
            value_labels: None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![bad_mark.clone()],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        };
        let err = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap_err();
        assert!(
            matches!(err, ChartError::InvalidInput { field: "marks", .. }),
            "expected marks InvalidInput for {bad_mark:?}, got {err:?}"
        );
    }

    // Also verify varianceBridge and footballField enforce slot bounds directly.
    let vb = VarianceBridgeInput {
        steps: vec![VarianceBridgeStepInput {
            label: "S0".to_owned(),
            kind: BridgeStepKind::Total,
            value: 10.0,
            color: None,
            value_label: None,
        }],
        total_color: None,
        positive_color: None,
        negative_color: None,
        total_label: None,
        positive_label: None,
        negative_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 10.0,
            shape: None,
            label: None,
            label_placement: None,
            color: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert!(matches!(
        render_variance_bridge(&vb, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));

    let ff = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![FootballFieldRangeInput {
                label: "R0".to_owned(),
                low: 10.0,
                high: 20.0,
                midpoint: None,
                color: None,
            }],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        domain_mode: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 1,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert!(matches!(
        render_football_field(&ff, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}

#[test]
fn c06_scenario_2_growth_arrow_programmatic_validation_and_domain_values() {
    use crate::charts::{GrowthArrowMark, collect_mark_domain_values, collect_mark_legend_entries};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    // -0.0 normalization in collect_mark_domain_values & legend exclusion.
    let valid_marks = vec![ChartMark::GrowthArrow(GrowthArrowMark {
        start_index: 0,
        end_index: 1,
        start_series_index: None,
        end_series_index: None,
        start_value: -0.0,
        end_value: 25.0,
        label: "+25".to_owned(),
        color: None,
        style: crate::spec::GrowthArrowStyle::Pill,
    })];
    let domain_vals = collect_mark_domain_values(&valid_marks).unwrap();
    assert_eq!(domain_vals.len(), 2);
    assert_eq!(domain_vals[0].to_bits(), 0.0_f64.to_bits());
    assert_eq!(domain_vals[1], 25.0);
    assert!(collect_mark_legend_entries(&valid_marks, &theme).is_empty());

    let bad_arrows = [
        GrowthArrowMark {
            start_index: 2,
            end_index: 0,
            start_series_index: None,
            end_series_index: None,
            start_value: 10.0,
            end_value: 20.0,
            label: "+10".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        },
        GrowthArrowMark {
            start_index: 0,
            end_index: 2,
            start_series_index: None,
            end_series_index: None,
            start_value: 10.0,
            end_value: 20.0,
            label: "+10".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        },
        GrowthArrowMark {
            start_index: 1,
            end_index: 1,
            start_series_index: None,
            end_series_index: None,
            start_value: 10.0,
            end_value: 20.0,
            label: "0".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        },
        GrowthArrowMark {
            start_index: 0,
            end_index: 1,
            start_series_index: None,
            end_series_index: None,
            start_value: f64::NAN,
            end_value: 20.0,
            label: "+10".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        },
        GrowthArrowMark {
            start_index: 0,
            end_index: 1,
            start_series_index: None,
            end_series_index: None,
            start_value: 10.0,
            end_value: f64::INFINITY,
            label: "+10".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        },
        GrowthArrowMark {
            start_index: 0,
            end_index: 1,
            start_series_index: None,
            end_series_index: None,
            start_value: 10.0,
            end_value: 20.0,
            label: "   ".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        },
        GrowthArrowMark {
            start_index: 0,
            end_index: 1,
            start_series_index: None,
            end_series_index: None,
            start_value: 10.0,
            end_value: 20.0,
            label: "bad\nlabel".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        },
    ];

    for bad in bad_arrows {
        let tb = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["A".to_owned(), "B".to_owned()],
            values: vec![10.0, 20.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            value_label_mode: crate::charts::ValueLabelMode::None,
            value_labels: None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![ChartMark::GrowthArrow(bad)],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        };
        assert!(matches!(
            render_timeline_bars(&tb, vp, &theme, &shaper),
            Err(ChartError::InvalidInput { field: "marks", .. })
        ));
    }

    // Non-finite start/end rejected by collect_mark_domain_values directly.
    assert!(matches!(
        collect_mark_domain_values(&[ChartMark::GrowthArrow(GrowthArrowMark {
            start_index: 0,
            end_index: 1,
            start_series_index: None,
            end_series_index: None,
            start_value: f64::NEG_INFINITY,
            end_value: 1.0,
            label: "x".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        })]),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}

#[test]
fn category_line_programmatic_validation_and_domain_isolation() {
    use crate::charts::{
        CategoryLineMark, CategoryLinePosition, FootballFieldInput, FootballFieldMode,
        FootballFieldRangeInput, MarkLabelPlacement, VarianceBridgeInput, VarianceBridgeStepInput,
        render_football_field, render_variance_bridge,
    };
    use crate::spec::BridgeStepKind;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    // CategoryLine contributes zero values to collect_mark_domain_values.
    let domain_vals = collect_mark_domain_values(&[
        ChartMark::CategoryLine(CategoryLineMark {
            category_index: 0,
            position: CategoryLinePosition::Start,
            label: Some("Split".to_owned()),
            label_placement: Some(MarkLabelPlacement::Inline),
            color: None,
            line_style: None,
        }),
        ChartMark::CategoryLine(CategoryLineMark {
            category_index: 1,
            position: CategoryLinePosition::End,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        }),
    ])
    .unwrap();
    assert!(domain_vals.is_empty());

    // Invalid programmatic CategoryLine marks fail fast with ChartError::InvalidInput { field: "marks" }.
    let invalid_marks = [
        CategoryLineMark {
            category_index: 2,
            position: CategoryLinePosition::Center,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        },
        CategoryLineMark {
            category_index: 0,
            position: CategoryLinePosition::Start,
            label: None,
            label_placement: Some(MarkLabelPlacement::Inline),
            color: None,
            line_style: None,
        },
        CategoryLineMark {
            category_index: 0,
            position: CategoryLinePosition::End,
            label: None,
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
            line_style: None,
        },
        CategoryLineMark {
            category_index: 0,
            position: CategoryLinePosition::Center,
            label: Some("   ".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        },
        CategoryLineMark {
            category_index: 0,
            position: CategoryLinePosition::Center,
            label: Some("Bad\nLabel".to_owned()),
            label_placement: None,
            color: None,
            line_style: None,
        },
    ];
    for bad in invalid_marks {
        let tb = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["A".to_owned(), "B".to_owned()],
            values: vec![10.0, 20.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            value_label_mode: crate::charts::ValueLabelMode::None,
            value_labels: None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![ChartMark::CategoryLine(bad.clone())],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        };
        assert!(
            matches!(
                render_timeline_bars(&tb, vp, &theme, &shaper),
                Err(ChartError::InvalidInput { field: "marks", .. })
            ),
            "expected marks InvalidInput for {bad:?}"
        );
    }

    // Slot bounds enforced directly on varianceBridge and footballField.
    let vb = VarianceBridgeInput {
        steps: vec![VarianceBridgeStepInput {
            label: "S0".to_owned(),
            kind: BridgeStepKind::Total,
            value: 10.0,
            color: None,
            value_label: None,
        }],
        total_color: None,
        positive_color: None,
        negative_color: None,
        total_label: None,
        positive_label: None,
        negative_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::CategoryLine(CategoryLineMark {
            category_index: 1,
            position: CategoryLinePosition::Center,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert!(matches!(
        render_variance_bridge(&vb, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));

    let ff = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![FootballFieldRangeInput {
                label: "R0".to_owned(),
                low: 10.0,
                high: 20.0,
                midpoint: None,
                color: None,
            }],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        domain_mode: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::CategoryLine(CategoryLineMark {
            category_index: 1,
            position: CategoryLinePosition::Start,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    assert!(matches!(
        render_football_field(&ff, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}
