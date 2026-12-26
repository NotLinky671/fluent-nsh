//! The WinUI Gallery ColorPicker specimen.
//!
//! The gallery page's ColorPicker sits beside the options that drive it: the
//! visibility checkboxes, the spectrum-shape radio group and a rectangle
//! filled with the chosen color. The alpha-slider and alpha-text checkboxes
//! stay checked and disabled until `Alpha Enabled` turns them on.

use fluent_nsh::{
    controls::{
        CheckboxState, ColorPickerSettings, ColorSpectrumShape, fluent_checkbox,
        fluent_color_picker, fluent_radio, fluent_radio_buttons,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

/// A two-state checkbox binding: the checkbox's state follows `value` and its
/// change handler writes the signal back.
fn toggle(value: Signal<bool>) -> Prop<CheckboxState> {
    Prop::bind(move || {
        if value.get() {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        }
    })
}

fn flag(value: Signal<bool>) -> Prop<bool> {
    Prop::bind(move || value.get())
}

/// The options column the gallery places beside the picker.
#[derive(Clone, Copy)]
struct OptionsState {
    color: Signal<Rgba>,
    more_button: Signal<bool>,
    color_slider: Signal<bool>,
    channel_input: Signal<bool>,
    hex_input: Signal<bool>,
    alpha: Signal<bool>,
    alpha_slider: Signal<bool>,
    alpha_text: Signal<bool>,
    shape: Signal<ColorSpectrumShape>,
}

fn options(palette: Palette, state: OptionsState) -> impl IntoElement {
    let OptionsState {
        color,
        more_button,
        color_slider,
        channel_input,
        hex_input,
        alpha,
        alpha_slider,
        alpha_text,
        shape,
    } = state;
    let disabled_by_alpha = Prop::bind(move || !alpha.get());
    view()
        .flex_col()
        .w_full()
        .child(fluent_checkbox(
            "IsMoreButtonVisible",
            toggle(more_button),
            false,
            move |state| more_button.set(state == CheckboxState::Checked),
        ))
        .child(fluent_checkbox(
            "IsColorSliderVisible",
            toggle(color_slider),
            false,
            move |state| color_slider.set(state == CheckboxState::Checked),
        ))
        .child(fluent_checkbox(
            "IsColorChannelTextInputVisible",
            toggle(channel_input),
            false,
            move |state| channel_input.set(state == CheckboxState::Checked),
        ))
        .child(fluent_checkbox(
            "IsHexInputVisible",
            toggle(hex_input),
            false,
            move |state| hex_input.set(state == CheckboxState::Checked),
        ))
        .child(fluent_checkbox(
            "Alpha Enabled",
            toggle(alpha),
            false,
            move |state| alpha.set(state == CheckboxState::Checked),
        ))
        .child(fluent_checkbox(
            "IsAlphaSliderVisible",
            toggle(alpha_slider),
            disabled_by_alpha,
            move |state| alpha_slider.set(state == CheckboxState::Checked),
        ))
        .child(fluent_checkbox(
            "IsAlphaTextInputVisible",
            toggle(alpha_text),
            disabled_by_alpha,
            move |state| alpha_text.set(state == CheckboxState::Checked),
        ))
        .child(view().child(fluent_radio_buttons(
            "Colorspectrum shape",
            [
                fluent_radio(
                    "Box",
                    Prop::bind(move || shape.get() == ColorSpectrumShape::Box),
                    false,
                    move || shape.set(ColorSpectrumShape::Box),
                ),
                fluent_radio(
                    "Ring",
                    Prop::bind(move || shape.get() == ColorSpectrumShape::Ring),
                    false,
                    move || shape.set(ColorSpectrumShape::Ring),
                ),
            ],
        )))
        .child(
            view()
                .mt(px(12.0))
                .flex_col()
                .w_full()
                .child(
                    text("ColorPicker applied on a Rectangle")
                        .text_size(px(14.0))
                        .text_color(palette.ink),
                )
                .child(
                    view()
                        .mt(px(12.0))
                        .w_full()
                        .h(px(100.0))
                        .border_1()
                        .border_color(palette.border)
                        .bg(move || color.get().to_hsla()),
                ),
        )
}

#[component]
fn ColorPickerSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "ColorPicker",
        FluentWindowOptions::default(),
        theme,
        || {
            let palette = FluentTheme::current().palette();
            // The probe's disabled fixture: the gallery page has no switch for IsEnabled.
            let disabled = std::env::args().any(|arg| arg == "--probe-disabled");
            let color = signal(Rgba {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            });
            let more_button = signal(false);
            let color_slider = signal(true);
            let channel_input = signal(true);
            let hex_input = signal(true);
            let alpha = signal(false);
            let alpha_slider = signal(true);
            let alpha_text = signal(true);
            let shape = signal(ColorSpectrumShape::Box);

            let settings = ColorPickerSettings::new()
                .is_more_button_visible(flag(more_button))
                .is_color_slider_visible(flag(color_slider))
                .is_color_channel_text_input_visible(flag(channel_input))
                .is_hex_input_visible(flag(hex_input))
                .alpha_enabled(flag(alpha))
                .is_alpha_slider_visible(flag(alpha_slider))
                .is_alpha_text_input_visible(flag(alpha_text))
                .spectrum_shape(Prop::bind(move || shape.get()))
                .disabled(disabled);

            let picker = fluent_color_picker(color, settings, move |next| color.set(next));

            let card = view()
                .flex_row()
                .w_full()
                .items_stretch()
                .rounded(px(8.0))
                .border_1()
                .border_color(palette.section_border)
                .overflow_hidden()
                .bg(palette.canvas)
                .child(
                    view()
                        .flex_grow(1.0)
                        .min_w(px(0.0))
                        .p(px(20.0))
                        .items_start()
                        .child(view().w(px(312.0)).child(picker)),
                )
                .child(
                    view()
                        .flex_none()
                        .w(px(264.0))
                        .bg(palette.control_fill)
                        .border_l_1()
                        .border_l_color(palette.border)
                        .px(px(12.0))
                        .py(px(20.0))
                        .child(options(
                            palette,
                            OptionsState {
                                color,
                                more_button,
                                color_slider,
                                channel_input,
                                hex_input,
                                alpha,
                                alpha_slider,
                                alpha_text,
                                shape,
                            },
                        )),
                );

            specimen(view().w_full().child(card))
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<ColorPickerSpecimen>(),
        FluentAppOptions {
            title: "ColorPicker".to_owned(),
            app_id: "dev.fluent.nsh.showcase.color-picker".to_owned(),
            size: (1180, 620),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
