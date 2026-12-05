//! The CheckBox specimen.
//!
//! WinUI's CheckBox page cases: a two-state checkbox, a three-state checkbox
//! with its cycle control, the disabled marks for all three values, and a
//! label long enough to wrap so the mark's top alignment can be reviewed.

use fluent_nsh::{
    controls::{ButtonAppearance, CheckboxState, fluent_button, fluent_checkbox},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

fn value(state: CheckboxState) -> &'static str {
    match state {
        CheckboxState::Unchecked => "Unchecked",
        CheckboxState::Checked => "Checked",
        CheckboxState::Mixed => "Mixed",
    }
}

/// A two-state checkbox and the value it reports.
fn two_state(palette: Palette) -> impl IntoElement {
    let checked = signal(false);
    view()
        .items_start()
        .gap_2()
        .child(fluent_checkbox(
            "Two-state checkbox",
            computed(move || {
                if checked.get() {
                    CheckboxState::Checked
                } else {
                    CheckboxState::Unchecked
                }
            }),
            false,
            move |state| checked.set(state == CheckboxState::Checked),
        ))
        .child(
            text(move || {
                String::from(if checked.get() {
                    "Two-state checkbox is checked"
                } else {
                    "Two-state checkbox is unchecked"
                })
            })
            .text_size(px(14.0))
            .text_color(palette.muted),
        )
}

/// A three-state checkbox: pressing cycles Checked and Unchecked, the button
/// supplies the app-driven Mixed value WinUI's page demonstrates.
fn three_state(palette: Palette) -> impl IntoElement {
    let state = signal(CheckboxState::Unchecked);
    view()
        .items_start()
        .gap_2()
        .child(fluent_checkbox(
            "Three-state checkbox",
            computed(move || state.get()),
            false,
            move |next| state.set(next),
        ))
        .child(fluent_button(
            "Cycle value",
            ButtonAppearance::Default,
            false,
            move || {
                state.set(match state.get_untracked() {
                    CheckboxState::Unchecked => CheckboxState::Checked,
                    CheckboxState::Checked => CheckboxState::Mixed,
                    CheckboxState::Mixed => CheckboxState::Unchecked,
                })
            },
        ))
        .child(
            text(move || format!("Three-state checkbox is {}", value(state.get())))
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

/// The three values on a disabled control, plus one live control so the
/// specimen still exercises a press.
fn disabled(palette: Palette) -> impl IntoElement {
    view()
        .items_start()
        .gap_2()
        .child(fluent_checkbox(
            "Disabled unchecked checkbox",
            CheckboxState::Unchecked,
            true,
            |_| {},
        ))
        .child(fluent_checkbox(
            "Disabled checked checkbox",
            CheckboxState::Checked,
            true,
            |_| {},
        ))
        .child(fluent_checkbox(
            "Disabled mixed checkbox",
            CheckboxState::Mixed,
            true,
            |_| {},
        ))
        .child(
            text("The three marks above sit in WinUI's disabled states.")
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

/// A label that wraps: the mark column is 20 wide and vertically centered on
/// the whole row (the template centers it), while the content starts 5 DIP down.
fn wrapping(palette: Palette) -> impl IntoElement {
    view()
        .items_start()
        .gap_2()
        .child(
            view().w(px(260.0)).child(fluent_checkbox(
                "This is a longer checkbox label that wraps onto a second line and keeps the mark centered",
                CheckboxState::Unchecked,
                false,
                |_| {},
            )),
        )
        .child(
            text("The label wraps inside a 260 DIP box; the mark stays centered on the row.")
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

#[component]
fn CheckboxSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "CheckBox",
        FluentWindowOptions::default(),
        theme,
        || {
            let palette = FluentTheme::current().palette();
            specimen(
                view()
                    .gap(px(24.0))
                    .child(two_state(palette))
                    .child(three_state(palette))
                    .child(disabled(palette))
                    .child(wrapping(palette)),
            )
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<CheckboxSpecimen>(),
        FluentAppOptions {
            title: "CheckBox".to_owned(),
            app_id: "dev.fluent.nsh.showcase.checkbox".to_owned(),
            size: (720, 520),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
