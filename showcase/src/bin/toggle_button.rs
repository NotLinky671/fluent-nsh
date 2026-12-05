//! The ToggleButton specimen.
//!
//! WinUI Gallery's ToggleButton page: a plain toggle, one with custom content,
//! an icon toggle, a pre-checked one and disabled ones. The readouts expose app
//! state, including a count of icon toggle callbacks so the probe can spot
//! duplicate activations. The checkbox disables a native group so the probe
//! can watch its checked child keep its state while inheriting disablement.

use fluent_nsh::{
    controls::{
        CheckboxState, fluent_checkbox, fluent_switch, fluent_toggle_button,
        fluent_toggle_button_with, fluent_toggle_icon_button,
    },
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_base::toggle_group;
use nsh_core::{element::ImageSrc, prelude::*};

const BOLD_ICON: &str = include_str!("../../../assets/settings-20-regular.svg");

fn state(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn readout(palette: Palette, label: &'static str, value: Signal<bool>) -> impl IntoElement {
    text(move || format!("{label}: {}", state(value.get())))
        .text_size(px(14.0))
        .text_color(palette.muted)
}

#[component]
fn ToggleButtonSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "ToggleButton",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let bold = signal(false);
            let italic = signal(false);
            let underline = signal(false);
            let underline_changes = signal(0_u32);
            let pinned = signal(true);
            let custom = signal(true);
            let group_disabled = signal(false);
            specimen(
                view()
                    .items_start()
                    .gap(px(16.0))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .child(fluent_toggle_button("Bold", bold, false, move |on| {
                                bold.set(on)
                            }))
                            .child(readout(palette, "Bold", bold)),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .child(fluent_toggle_button("Italic", italic, false, move |on| {
                                italic.set(on)
                            }))
                            .child(readout(palette, "Italic", italic)),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .child(fluent_toggle_icon_button(
                                "Underline",
                                underline,
                                false,
                                move |on| {
                                    underline_changes.update(|count| *count += 1);
                                    underline.set(on);
                                },
                                svg(ImageSrc::svg_markup(BOLD_ICON)).size(px(16.0)),
                            ))
                            .child(readout(palette, "Underline", underline))
                            .child(
                                text(move || {
                                    format!("Underline changes: {}", underline_changes.get())
                                })
                                .text_size(px(14.0))
                                .text_color(palette.muted),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .child(toggle_group().disabled(group_disabled).child(
                                fluent_toggle_button("Pin to top", pinned, false, move |on| {
                                    pinned.set(on)
                                }),
                            ))
                            .child(readout(palette, "Pin to top", pinned)),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .child(fluent_toggle_button("Disabled (off)", false, true, |_| {}))
                            .child(fluent_toggle_button("Disabled (on)", true, true, |_| {})),
                    )
                    .child(fluent_toggle_button_with(
                        Prop::bind(|| Some(SharedString::from("Custom content"))),
                        custom,
                        false,
                        move |on| custom.set(on),
                        view().px(px(12.0)).child(
                            text("Custom content")
                                .text_size(px(14.0))
                                .accessibility_elements_hidden(true),
                        ),
                    ))
                    .child(fluent_checkbox(
                        "Disable Pin to top",
                        computed(move || {
                            if group_disabled.get() {
                                CheckboxState::Checked
                            } else {
                                CheckboxState::Unchecked
                            }
                        }),
                        false,
                        move |checked| group_disabled.set(checked == CheckboxState::Checked),
                    ))
                    .child(fluent_switch(
                        "Dark theme",
                        computed(move || appearance.get() == Appearance::Dark),
                        theme.palette().high_contrast,
                        move |checked| {
                            appearance.set(if checked {
                                Appearance::Dark
                            } else {
                                Appearance::Light
                            })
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
        FluentAppRoot::of::<ToggleButtonSpecimen>(),
        FluentAppOptions {
            title: "ToggleButton".to_owned(),
            app_id: "dev.fluent.nsh.showcase.toggle-button".to_owned(),
            size: (900, 640),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
