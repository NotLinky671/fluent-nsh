//! The SplitButton specimen.
//!
//! WinUI Gallery's split-button page: the primary half applies the colour the
//! control shows, the chevron half opens the colour list, and a sentence takes
//! whatever the primary half last applied.

use fluent_nsh::{
    controls::{fluent_menu_item_with_icon, fluent_split_button, fluent_switch},
    theme::{Appearance, FluentTheme},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

/// Light and dark halves of the WinUI Gallery font-colour palette.
const COLORS: [(&str, u32, u32); 8] = [
    ("Red", 0xd13438, 0xff99a4),
    ("Orange", 0xca5010, 0xf4bf75),
    ("Yellow", 0x986f0b, 0xf9e2af),
    ("Green", 0x107c10, 0x6ccb5f),
    ("Blue", 0x0078d4, 0x77b7f7),
    ("Indigo", 0x4f52b2, 0xb4b8ff),
    ("Violet", 0x8764b8, 0xd1b9ff),
    ("Gray", 0x52525b, 0xb4b4bb),
];

fn sentence_color(index: usize) -> AdaptiveColor {
    AdaptiveColor::rgb(COLORS[index].1, COLORS[index].2)
}

/// The flyout's colour rows. Choosing one selects it and applies it, then the
/// menu closes itself.
fn color_menu(selected: Signal<usize>, applied: Signal<usize>) -> impl IntoElement {
    let mut menu = view().flex_col();
    for (index, (name, light, dark)) in COLORS.iter().copied().enumerate() {
        menu = menu.child(fluent_menu_item_with_icon(
            name,
            false,
            move || {
                selected.set(index);
                applied.set(index);
            },
            view()
                .size(px(16.0))
                .rounded(px(2.0))
                .bg(AdaptiveColor::rgb(light, dark)),
        ));
    }
    menu
}

fn theme_switch(appearance: Signal<Appearance>, theme: FluentTheme) -> impl IntoElement {
    fluent_switch(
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
    )
}

#[component]
fn SplitButtonSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "SplitButton",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let selected = signal(3_usize);
            let applied = signal(3_usize);
            let presses = signal(0_u32);
            specimen(
                view()
                    .items_start()
                    .gap(px(32.0))
                    .child(
                        view()
                            .items_start()
                            .gap(px(12.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(20.0))
                                    .child(fluent_split_button(
                                        Prop::bind(move || {
                                            SharedString::from(COLORS[selected.get()].0)
                                        }),
                                        false,
                                        None,
                                        false,
                                        |_| {},
                                        move || {
                                            applied.set(selected.get_untracked());
                                            presses.update(|count| *count += 1);
                                        },
                                        color_menu(selected, applied),
                                    ))
                                    .child(
                                        text("The quick brown fox jumps over the lazy dog.")
                                            .text_size(px(20.0))
                                            .text_color(move || sentence_color(applied.get())),
                                    ),
                            )
                            .child(
                                text(move || {
                                    format!(
                                        "Primary presses: {}. Selected: {}. Applied: {}.",
                                        presses.get(),
                                        COLORS[selected.get()].0,
                                        COLORS[applied.get()].0,
                                    )
                                })
                                .text_size(px(14.0))
                                .text_color(palette.muted),
                            ),
                    )
                    .child(
                        view()
                            .items_start()
                            .gap(px(12.0))
                            .child(
                                text("Disabled")
                                    .text_size(px(14.0))
                                    .text_color(palette.muted),
                            )
                            .child(fluent_split_button(
                                "Red",
                                true,
                                None,
                                false,
                                |_| {},
                                || {},
                                color_menu(selected, applied),
                            )),
                    )
                    .child(theme_switch(appearance, theme)),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<SplitButtonSpecimen>(),
        FluentAppOptions {
            title: "SplitButton".to_owned(),
            app_id: "dev.fluent.nsh.showcase.split-button".to_owned(),
            size: (900, 640),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
