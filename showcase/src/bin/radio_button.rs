//! The RadioButton specimen.
//!
//! WinUI Gallery's RadioButton page: an `Options:` group whose selection is
//! reported as text, and the Background and Border colour groups whose
//! `MaxColumns="3"` layouts preview the choice. The last two cases are the ones
//! the page leaves to the style guide: the disabled ring and a label long
//! enough to wrap under the 20 DIP mark.

use fluent_nsh::{
    controls::{fluent_radio, fluent_radio_buttons, fluent_radio_buttons_row},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

/// Gallery's first example: the group reports the selected option as text.
fn options(palette: Palette) -> impl IntoElement {
    let selected = signal("Option 1");
    let option = |label: &'static str| {
        fluent_radio(
            label,
            computed(move || selected.get() == label),
            false,
            move || selected.set(label),
        )
    };
    view()
        .items_start()
        .gap_2()
        .child(fluent_radio_buttons(
            "Options:",
            [option("Option 1"), option("Option 2"), option("Option 3")],
        ))
        .child(
            text(move || format!("You selected {}", selected.get()))
                .text_size(px(14.0))
                .text_color(palette.ink),
        )
}

/// Gallery's second example: two `MaxColumns="3"` groups, each repainting a
/// 50 DIP preview. The colours are the page's: Green, Yellow and White for the
/// background; Yellow, Green and White for the border under a gold default.
fn colours(palette: Palette) -> impl IntoElement {
    let background = signal("Green");
    let border = signal("Yellow");
    let green = AdaptiveColor::rgb(0x0000_8000, 0x0000_8000);
    let yellow = AdaptiveColor::rgb(0x00ff_ff00, 0x00ff_ff00);
    let white = AdaptiveColor::rgb(0x00ff_ffff, 0x00ff_ffff);
    let gold = AdaptiveColor::rgb(0x00ff_d700, 0x00ff_d700);
    let background_option = |label: &'static str| {
        fluent_radio(
            label,
            computed(move || background.get() == label),
            false,
            move || background.set(label),
        )
    };
    let border_option = |label: &'static str| {
        fluent_radio(
            label,
            computed(move || border.get() == label),
            false,
            move || border.set(label),
        )
    };
    let swatch = move |selection: &'static str| match selection {
        "Green" => green,
        "Yellow" => yellow,
        _ => white,
    };
    view()
        .items_start()
        .gap_3()
        .child(fluent_radio_buttons_row(
            "Background",
            [
                background_option("Green"),
                background_option("Yellow"),
                background_option("White"),
            ],
        ))
        .child(
            view()
                .h(px(50.0))
                .my(px(10.0))
                .flex_1()
                .min_w(px(120.0))
                .border(px(10.0))
                .border_color(gold)
                .bg(move || swatch(background.get())),
        )
        .child(fluent_radio_buttons_row(
            "Border",
            [
                border_option("Yellow"),
                border_option("Green"),
                border_option("White"),
            ],
        ))
        .child(
            view()
                .h(px(50.0))
                .my(px(10.0))
                .flex_1()
                .min_w(px(120.0))
                .border(px(10.0))
                .border_color(move || swatch(border.get()))
                .bg(white),
        )
        .child(
            text(move || format!("Background: {}, Border: {}", background.get(), border.get()))
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

/// The disabled ring for both values. A disabled option keeps
/// `ControlStrongStrokeColorDisabled` and drops the fill; a disabled selected
/// option uses `AccentFillColorDisabled`.
fn disabled(palette: Palette) -> impl IntoElement {
    view()
        .items_start()
        .gap_2()
        .child(fluent_radio("Disabled option", false, true, || {}))
        .child(fluent_radio("Disabled selected option", true, true, || {}))
        .child(
            text("The disabled ring holds the strong stroke; the disabled glyph rests at the pointer-over size.")
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
}

/// A label that wraps: the mark cell is 20 wide and top-aligned, so the second
/// line starts under the label rather than under the mark.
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
                    .child(options(palette))
                    .child(colours(palette))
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
