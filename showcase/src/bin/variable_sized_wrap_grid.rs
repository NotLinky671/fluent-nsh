//! The VariableSizedWrapGrid specimen: the WinUI Gallery VariableSizedWrapGrid
//! example.
//!
//! A 400 DIP wide VariableSizedWrapGrid holds four rectangles in 44 DIP tiles
//! with `MaximumRowsOrColumns` 3: Red (1 × 1), Blue (row span 2, 80 DIP tall),
//! Green (column span 2, 80 DIP wide) and Yellow (2 × 2, 80 × 80). The options
//! column uses WinUI Gallery's `Vertical` default and a Horizontal / Vertical
//! radio group that switches `Orientation` live. VariableSizedWrapGrid is a
//! Panel, not a Control: it has no template, visual states or animation, so
//! every option change relayouts immediately.

use fluent_nsh::{
    controls::{
        RadioOption, TextBlockSettings, TextWrapping, VariableSizedWrapGridOrientation,
        VariableSizedWrapGridSettings, fluent_radio, fluent_radio_buttons, fluent_text_block,
        fluent_variable_sized_wrap_grid,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    fluent_text_block(
        label,
        TextBlockSettings::new()
            .font_size(12.0_f32)
            .wrapping(TextWrapping::Wrap)
            .foreground(palette.muted),
    )
}

fn orientation_radio(
    label: &'static str,
    orientation: Signal<VariableSizedWrapGridOrientation>,
    option: VariableSizedWrapGridOrientation,
) -> RadioOption {
    fluent_radio(
        label,
        computed(move || orientation.get() == option),
        false,
        move || orientation.set(option),
    )
}

#[component]
fn VariableSizedWrapGridSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "VariableSizedWrapGrid",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();

            let orientation = signal(VariableSizedWrapGridOrientation::Vertical);

            let sample = fluent_variable_sized_wrap_grid(
                VariableSizedWrapGridSettings::new()
                    .orientation(orientation)
                    .item_width(44.0_f32)
                    .item_height(44.0_f32)
                    .maximum_rows_or_columns(3_i32),
                |grid| {
                    grid.child(
                        view()
                            .label("Red rectangle")
                            .bg(AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                    )
                    .child_with_spans(
                        2_i32,
                        1_i32,
                        view()
                            .label("Blue rectangle")
                            .h(px(80.0))
                            .bg(AdaptiveColor::rgb(0x0000FF, 0x0000FF)),
                    )
                    .child_with_spans(
                        1_i32,
                        2_i32,
                        view()
                            .label("Green rectangle")
                            .w(px(80.0))
                            .bg(AdaptiveColor::rgb(0x008000, 0x008000)),
                    )
                    .child_with_spans(
                        2_i32,
                        2_i32,
                        view()
                            .label("Yellow rectangle")
                            .w(px(80.0))
                            .h(px(80.0))
                            .bg(AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)),
                    )
                },
            )
            .label("VariableSizedWrapGrid sample")
            .w(px(400.0));

            let options = view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(fluent_radio_buttons(
                    "Orientation",
                    [
                        orientation_radio(
                            "Horizontal",
                            orientation,
                            VariableSizedWrapGridOrientation::Horizontal,
                        ),
                        orientation_radio(
                            "Vertical",
                            orientation,
                            VariableSizedWrapGridOrientation::Vertical,
                        ),
                    ],
                ))
                .child(
                    view().w(px(360.0)).child(caption(
                        palette,
                        "Orientation switches the 44 DIP tiles between columns and rows; the 2 × 2 Yellow tile stays 80 × 80 and is centered in its 88 DIP slot.",
                    )),
                );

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
                                text("VariableSizedWrapGrid")
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(view().w_full().child(caption(
                                palette,
                                "ItemWidth, ItemHeight, RowSpan, ColumnSpan and MaximumRowsOrColumns lay out the four rectangles; VariableSizedWrapGrid is a Panel with no animation, so changes apply immediately.",
                            ))),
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
        FluentAppRoot::of::<VariableSizedWrapGridSpecimen>(),
        FluentAppOptions {
            title: "VariableSizedWrapGrid".to_owned(),
            app_id: "dev.fluent.nsh.showcase.variable_sized_wrap_grid".to_owned(),
            size: (900, 560),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
