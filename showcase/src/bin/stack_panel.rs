//! The StackPanel specimen: the WinUI Gallery StackPanel example.
//!
//! A vertical StackPanel holds four 40 × 40 rectangles — Red, Blue, Green and
//! Yellow — with `Spacing` bound to a 0..16 slider (default 8). The options
//! column uses WinUI Gallery's `Vertical` default and a Horizontal / Vertical
//! radio group that switches `Orientation` live. StackPanel is a Panel, not a
//! Control: it has no template, visual states or animation, so every option
//! change relayouts immediately.

use fluent_nsh::{
    controls::{
        SliderSettings, SliderSnapTo, SliderTickPlacement, StackPanelOrientation,
        StackPanelSettings, fluent_radio, fluent_radio_buttons, fluent_slider, fluent_stack_panel,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(palette.muted)
}

fn block(label: &'static str, color: AdaptiveColor) -> impl Element + Styled {
    // The WinUI Gallery sample declares fixed 40 × 40 Rectangles. WinUI's
    // default Stretch alignment centers fixed-size children on the cross axis;
    // NSH flex keeps explicit cross sizes at the start, so `.self_center()`
    // restores the centered position shown by the official sample.
    view()
        .label(label)
        .w(px(40.0))
        .h(px(40.0))
        .bg(color)
        .self_center()
}

fn orientation_radio(
    label: &'static str,
    orientation: Signal<StackPanelOrientation>,
    option: StackPanelOrientation,
) -> fluent_nsh::controls::RadioOption {
    fluent_radio(
        label,
        computed(move || orientation.get() == option),
        false,
        move || orientation.set(option),
    )
}

#[component]
fn StackPanelSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "StackPanel",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();

            let orientation = signal(StackPanelOrientation::Vertical);
            let spacing = signal(8.0_f64);
            let spacing_dips: Prop<f32> = computed(move || spacing.get().round() as f32).into();

            let sample = fluent_stack_panel(
                StackPanelSettings::new()
                    .orientation(orientation)
                    .spacing(spacing_dips),
                |stack| {
                    stack
                        .child(block(
                            "Red rectangle",
                            AdaptiveColor::rgb(0xFF0000, 0xFF0000),
                        ))
                        .child(block(
                            "Blue rectangle",
                            AdaptiveColor::rgb(0x0000FF, 0x0000FF),
                        ))
                        .child(block(
                            "Green rectangle",
                            AdaptiveColor::rgb(0x008000, 0x008000),
                        ))
                        .child(block(
                            "Yellow rectangle",
                            AdaptiveColor::rgb(0xFFFF00, 0xFFFF00),
                        ))
                },
            )
            .label("StackPanel sample")
            .min_w(px(200.0))
            .min_h(px(200.0));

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
                            StackPanelOrientation::Horizontal,
                        ),
                        orientation_radio(
                            "Vertical",
                            orientation,
                            StackPanelOrientation::Vertical,
                        ),
                    ],
                ))
                .child(
                    view().w(px(240.0)).child(fluent_slider(
                        "Spacing",
                        spacing,
                        SliderSettings::new()
                            .range(0.0, 16.0)
                            .step(1.0)
                            .tick_marks(
                                1.0,
                                SliderTickPlacement::Outside,
                            )
                            .snaps_to(SliderSnapTo::Ticks),
                        move |next| spacing.set(next),
                    )),
                )
                .child(caption(
                    palette,
                    "Orientation switches the 40 × 40 rectangles between a column and a row; Spacing is 0..16 DIP, snapping to ticks.",
                ));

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
                                text("StackPanel")
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(caption(
                                palette,
                                "Orientation and Spacing lay out four 40 × 40 rectangles in a single line; StackPanel has no animation, so changes apply immediately.",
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
        FluentAppRoot::of::<StackPanelSpecimen>(),
        FluentAppOptions {
            title: "StackPanel".to_owned(),
            app_id: "dev.fluent.nsh.showcase.stack_panel".to_owned(),
            size: (900, 560),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
