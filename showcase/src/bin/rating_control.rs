//! The RatingControl specimen.
//!
//! WinUI Gallery's RatingControl page shows two examples: a rating the app
//! sets and the user can change, and a read-only one that only displays an
//! average. Both are here, plus the states the page leaves out — an unrated row
//! that draws its `PlaceholderValue`, a disabled one, and one with
//! `IsClearEnabled` off so a drag out of the band has a floor to stop at. Each
//! row writes its value out beside it so a probe can check the value without
//! reading pixels, and the rating counts the changes it asks its owner for so a
//! press that rated twice would show.
//!
//! The specimen is also the page to try the settings on: a slider drives the
//! placeholder's value, the `IsClearEnabled` checkbox flips the last row, and
//! a theme switch moves the whole page between light and dark.

use fluent_nsh::{
    controls::{
        CheckboxState, RatingControlSettings, SliderSettings, fluent_checkbox,
        fluent_rating_control, fluent_slider, fluent_toggle_switch,
    },
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

/// `RatingControl` reads `-1` as "nothing rated", which is what a caption-less
/// row starts at when the Gallery has not set a value yet.
const UNSET: f64 = -1.0;

fn state(rating: f64) -> String {
    if rating < 0.0 {
        "not set".to_owned()
    } else {
        format!("{rating:.2}")
    }
}

fn readout(palette: Palette, label: &'static str, value: Signal<f64>) -> impl IntoElement {
    text(move || format!("{label}: {}", state(value.get())))
        .text_size(px(14.0))
        .text_color(palette.muted)
}

#[component]
fn RatingControlSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "RatingControl",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let dark = computed(move || appearance.get() == Appearance::Dark);
            // The page's own switch: light and dark, with the high-contrast
            // preview keeping its fixed palette so it stays readable there.
            let theme_switch = fluent_toggle_switch(
                Prop::bind(|| Some(SharedString::from("Dark theme"))),
                dark,
                palette.high_contrast,
                move |checked| {
                    appearance.set(if checked {
                        Appearance::Dark
                    } else {
                        Appearance::Light
                    });
                },
            );
            // The Gallery's first example: three stars, so the app owns the
            // value and the user moves it.
            let rating = signal(3.5_f64);
            // Every change the app is asked for, so a press that rates on both
            // the way down and the way up shows as two instead of one.
            let changes = signal(0_u32);
            let rated = signal(3.0_f64);
            // ...and the second: a read-only average the app sets to 4.25.
            let read_only = signal(4.25_f64);
            // A read-only row must never ask its owner to change it. The probe
            // reads this count, so a stray key or click shows up as a number
            // instead of disappearing into a no-op callback.
            let requests = signal(0_u32);
            // A placeholder the page can drive: `PlaceholderValue` fills the
            // unrated row from zero up to `MaxRating`.
            let placeholder = signal(2.5_f64);
            // `IsClearEnabled` for the last row. Off by default so a drag out
            // of the band stops at one star until the box is ticked.
            let clear_enabled = signal(false);
            specimen(
                view()
                    .items_start()
                    .gap(px(24.0))
                    .child(theme_switch)
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(16.0))
                            .child(fluent_rating_control(
                                Prop::bind(|| Some(SharedString::from("Rating"))),
                                rating,
                                RatingControlSettings::new(),
                                move |next| {
                                    rating.set(next);
                                    changes.update(|count| *count += 1);
                                },
                            ))
                            .child(readout(palette, "Value", rating))
                            .child(
                                text(move || format!("Changes: {}", changes.get()))
                                    .text_size(px(14.0))
                                    .text_color(palette.muted),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(16.0))
                            .child(fluent_rating_control(
                                Prop::bind(|| Some(SharedString::from("Average"))),
                                read_only,
                                RatingControlSettings::new()
                                    .is_read_only(true)
                                    .placeholder_value(UNSET),
                                move |_| requests.update(|count| *count += 1),
                            ))
                            .child(
                                text(move || {
                                    format!(
                                        "Read-only: {} ({} requests)",
                                        state(read_only.get()),
                                        requests.get()
                                    )
                                })
                                .text_size(px(14.0))
                                .text_color(palette.muted),
                            ),
                    )
                    // The placeholder row and the slider that drives it: the
                    // slider sits under the row so the stars keep their own
                    // line, and its box is explicit because a horizontal
                    // slider stretches to its container as WinUI's default
                    // alignment does.
                    .child(
                        view()
                            .flex_col()
                            .items_start()
                            .gap(px(8.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(16.0))
                                    .child(fluent_rating_control(
                                        Prop::bind(|| None::<SharedString>),
                                        UNSET,
                                        RatingControlSettings::new().placeholder_value(placeholder),
                                        |_| {},
                                    ))
                                    .child(
                                        text(move || {
                                            format!("PlaceholderValue: {:.1}", placeholder.get())
                                        })
                                        .text_size(px(14.0))
                                        .text_color(palette.muted),
                                    ),
                            )
                            .child(view().w(px(320.0)).child(fluent_slider(
                                Prop::bind(|| Some(SharedString::from("Placeholder slider"))),
                                placeholder,
                                SliderSettings::new().range(0.0, 5.0).step(0.5),
                                move |next| placeholder.set(next),
                            ))),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(16.0))
                            .child(fluent_rating_control(
                                Prop::bind(|| Some(SharedString::from("Disabled"))),
                                3.0,
                                RatingControlSettings::new().disabled(true),
                                |_| {},
                            ))
                            .child(
                                text("Disabled, value 3")
                                    .text_size(px(14.0))
                                    .text_color(palette.muted),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(16.0))
                            .child(fluent_rating_control(
                                Prop::bind(|| Some(SharedString::from("No clear"))),
                                rated,
                                RatingControlSettings::new().is_clear_enabled(clear_enabled),
                                move |next| {
                                    rated.set(next);
                                    changes.update(|count| *count += 1);
                                },
                            ))
                            .child(readout(palette, "Locked", rated))
                            .child(
                                text(move || format!("IsClearEnabled {}", clear_enabled.get()))
                                    .text_size(px(14.0))
                                    .text_color(palette.muted),
                            )
                            .child(fluent_checkbox(
                                "IsClearEnabled",
                                computed(move || {
                                    if clear_enabled.get() {
                                        CheckboxState::Checked
                                    } else {
                                        CheckboxState::Unchecked
                                    }
                                }),
                                false,
                                move |state| {
                                    clear_enabled.set(state == CheckboxState::Checked);
                                },
                            )),
                    ),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<RatingControlSpecimen>(),
        FluentAppOptions {
            title: "RatingControl".to_owned(),
            app_id: "dev.fluent.nsh.showcase.rating-control".to_owned(),
            size: (900, 640),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
