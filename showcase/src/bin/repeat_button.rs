//! The RepeatButton specimen.
//!
//! WinUI Gallery has no RepeatButton page of its own; the control is exercised
//! through the NumberBox spinner. This page is the smallest surface that can
//! prove the behaviour: a counter that repeats while held, a second one with a
//! caller-chosen delay and interval, a disabled one, and a Reset so a probe can
//! run the same measurement twice.

use fluent_nsh::{
    controls::{
        ButtonAppearance, CheckboxState, fluent_button, fluent_checkbox, fluent_repeat_button,
        fluent_repeat_button_with, fluent_switch,
    },
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

fn counter(
    palette: Palette,
    label: &'static str,
    disabled: Signal<bool>,
    clicks: Signal<i32>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(16.0))
        .child(fluent_repeat_button(
            label,
            computed(move || disabled.get()),
            move || clicks.update(|count| *count += 1),
        ))
        .child(
            text(move || format!("{label}: {}", clicks.get()))
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

/// The same row with a caller-chosen `Delay` and `Interval`.
fn counter_timed(
    palette: Palette,
    label: &'static str,
    disabled: Signal<bool>,
    delay: u64,
    interval: u64,
    clicks: Signal<i32>,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(16.0))
        .child(fluent_repeat_button_with(
            label,
            computed(move || disabled.get()),
            delay,
            interval,
            move || clicks.update(|count| *count += 1),
        ))
        .child(
            text(move || format!("{label}: {}", clicks.get()))
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

#[component]
fn RepeatButtonSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "RepeatButton",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let disabled = signal(false);
            let clicks = signal(0);
            let fast = signal(0);
            specimen(
                view()
                    .items_start()
                    .gap(px(16.0))
                    .child(counter(palette, "Count up", disabled, clicks))
                    .child(counter_timed(
                        palette,
                        "Count fast",
                        disabled,
                        500,
                        100,
                        fast,
                    ))
                    .child(fluent_repeat_button("Disabled repeat", true, || {}))
                    .child(fluent_button(
                        "Reset",
                        ButtonAppearance::Default,
                        false,
                        move || {
                            clicks.set(0);
                            fast.set(0);
                        },
                    ))
                    .child(fluent_checkbox(
                        "Disable the repeat buttons",
                        computed(move || {
                            if disabled.get() {
                                CheckboxState::Checked
                            } else {
                                CheckboxState::Unchecked
                            }
                        }),
                        false,
                        move |checked| disabled.set(checked == CheckboxState::Checked),
                    ))
                    .child(fluent_switch(
                        "Dark theme",
                        computed(dark),
                        theme.palette().high_contrast,
                        move |checked| {
                            appearance.set(if checked {
                                Appearance::Dark
                            } else {
                                Appearance::Light
                            });
                        },
                    )),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<RepeatButtonSpecimen>(),
        FluentAppOptions {
            title: "RepeatButton".to_owned(),
            app_id: "dev.fluent.nsh.showcase.repeat-button".to_owned(),
            size: (900, 640),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
