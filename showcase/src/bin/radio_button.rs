//! The two WinUI Gallery RadioButton examples, plus disabled and wrapping cases
//! for native regression coverage.

use fluent_nsh::{
    controls::{fluent_radio, fluent_radio_buttons},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

#[path = "../../../examples/shared/radio_button.rs"]
mod gallery_examples;

fn disabled(palette: Palette) -> impl IntoElement {
    let last_enabled = signal(false);
    let disabled_activations = signal(0_u32);
    let disabled_select = move || disabled_activations.update(|count| *count += 1);
    view()
        .items_start()
        .gap_2()
        .child(fluent_radio_buttons(
            "Disabled options",
            [
                fluent_radio(
                    "Enabled option",
                    computed(move || !last_enabled.get()),
                    false,
                    move || last_enabled.set(false),
                ),
                fluent_radio("Disabled option", false, true, disabled_select),
                fluent_radio("Another enabled option", last_enabled, false, move || {
                    last_enabled.set(true)
                }),
            ],
        ))
        .child(fluent_radio(
            "Disabled selected option",
            true,
            true,
            disabled_select,
        ))
        .child(
            text(move || format!("Disabled activations: {}", disabled_activations.get()))
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

/// The mark is top-aligned; wrapped text lines start under the label.
fn wrapping(palette: Palette) -> impl IntoElement {
    view()
        .items_start()
        .gap_2()
        .child(
            view().w(px(260.0)).child(fluent_radio(
                "This is a longer radio label that wraps onto a second line while the ring stays at the top of the row",
                true,
                false,
                || {},
            )),
        )
        .child(
            text("The label wraps inside a 260 DIP box; the ring stays at the row's top.")
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

#[component]
fn RadioButtonSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "RadioButton",
        FluentWindowOptions::default(),
        theme,
        || {
            let palette = FluentTheme::current().palette();
            specimen(
                view()
                    .gap(px(24.0))
                    .child(gallery_examples::options(palette))
                    .child(gallery_examples::colours())
                    .child(disabled(palette))
                    .child(wrapping(palette)),
            )
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<RadioButtonSpecimen>(),
        FluentAppOptions {
            title: "RadioButton".to_owned(),
            app_id: "dev.fluent.nsh.showcase.radio-button".to_owned(),
            size: (720, 640),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
