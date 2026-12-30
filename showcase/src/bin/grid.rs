//! The Grid specimen: the WinUI Gallery Grid example.
//!
//! A Gray 240 × 160 Grid holds 50 × 50 Red, Blue, Green and Yellow rectangles
//! in a 3 × 3 grid of 50 DIP tracks. `Grid.Column`, `Grid.Row`,
//! `Grid.ColumnSpacing` and `Grid.RowSpacing` sliders on a second Auto-sized
//! Grid drive the red rectangle and the spacing live. Grid has no template or
//! animation: every slider change relayouts immediately.

use fluent_nsh::{
    controls::{GridLength, GridSettings, SliderSettings, fluent_grid, fluent_slider},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(palette.muted)
}

fn swatch(label: &'static str, color: AdaptiveColor) -> impl Element + Styled {
    view().label(label).w(px(50.0)).h(px(50.0)).bg(color)
}

#[component]
fn GridSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "Grid",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();

            let column_spacing = signal(8.0_f64);
            let row_spacing = signal(8.0_f64);
            let red_column = signal(0.0_f64);
            let red_row = signal(0.0_f64);

            let column_spacing_samples: Prop<f32> =
                computed(move || column_spacing.get().round() as f32).into();
            let row_spacing_samples: Prop<f32> =
                computed(move || row_spacing.get().round() as f32).into();
            let red_column_index: Prop<i32> =
                computed(move || red_column.get().round() as i32).into();
            let red_row_index: Prop<i32> = computed(move || red_row.get().round() as i32).into();

            let sample = fluent_grid(
                GridSettings::new()
                    .column_definitions([
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                    ])
                    .row_definitions([
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                    ])
                    .column_spacing(column_spacing_samples)
                    .row_spacing(row_spacing_samples)
                    .background(AdaptiveColor::rgb(0x808080, 0x808080)),
                |grid| {
                    // The official sample declares the red rectangle first.
                    grid.child_at(
                        red_row_index,
                        red_column_index,
                        swatch("Red rectangle", AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                    )
                    .child_at(
                        1_i32,
                        0_i32,
                        swatch("Blue rectangle", AdaptiveColor::rgb(0x0000FF, 0x0000FF)),
                    )
                    .child_at(
                        0_i32,
                        1_i32,
                        swatch("Green rectangle", AdaptiveColor::rgb(0x008000, 0x008000)),
                    )
                    .child_at(
                        1_i32,
                        1_i32,
                        swatch("Yellow rectangle", AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)),
                    )
                },
            )
            .label("Grid sample")
            .w(px(240.0))
            .h(px(160.0));

            let options = fluent_grid(
                GridSettings::new()
                    .column_definitions([GridLength::auto(), GridLength::auto()])
                    .row_definitions([
                        GridLength::auto(),
                        GridLength::auto(),
                        GridLength::auto(),
                        GridLength::auto(),
                    ])
                    .column_spacing(12.0_f32)
                    .row_spacing(12.0_f32),
                |grid| {
                    grid.child_at(0_i32, 0_i32, view().child(caption(palette, "Grid")))
                        .child_at(
                            1_i32,
                            0_i32,
                            view().ml(px(16.0)).w(px(180.0)).child(fluent_slider(
                                "ColumnSpacing",
                                column_spacing,
                                SliderSettings::new().range(0.0, 16.0).step(1.0),
                                move |next| column_spacing.set(next),
                            )),
                        )
                        .child_at(
                            1_i32,
                            1_i32,
                            view().h(px(110.0)).child(fluent_slider(
                                "RowSpacing",
                                row_spacing,
                                SliderSettings::new().range(0.0, 16.0).step(1.0).vertical(),
                                move |next| row_spacing.set(next),
                            )),
                        )
                        .child_at(2_i32, 0_i32, view().child(caption(palette, "Red block")))
                        .child_at(
                            3_i32,
                            0_i32,
                            view().ml(px(16.0)).w(px(180.0)).child(fluent_slider(
                                "Grid.Column",
                                red_column,
                                SliderSettings::new().range(0.0, 2.0).step(1.0),
                                move |next| red_column.set(next),
                            )),
                        )
                        .child_at(
                            3_i32,
                            1_i32,
                            view().h(px(110.0)).child(fluent_slider(
                                "Grid.Row",
                                red_row,
                                SliderSettings::new().range(0.0, 2.0).step(1.0).vertical(),
                                move |next| red_row.set(next),
                            )),
                        )
                },
            )
            .label("Grid options");

            specimen(
                view()
                    .flex_col()
                    .items_start()
                    .gap(px(24.0))
                    .child(
                        view()
                            .flex_col()
                            .items_start()
                            .gap(px(8.0))
                            .child(
                                text("Grid")
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(caption(
                                palette,
                                "RowDefinitions, ColumnDefinitions and spacing lay out a 3 × 3 grid; Grid.Column and Grid.Row move the red block.",
                            )),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_start()
                            .gap(px(32.0))
                            .child(sample)
                            .child(options),
                    ),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<GridSpecimen>(),
        FluentAppOptions {
            title: "Grid".to_owned(),
            app_id: "dev.fluent.nsh.showcase.grid".to_owned(),
            size: (960, 720),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
