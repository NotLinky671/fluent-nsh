//! The Viewbox specimen: the WinUI Gallery Viewbox example.
//!
//! A Gray 15 DIP bordered Border wraps a DarkGray StackPanel holding a row of
//! four 40 × 10 colour rectangles, a 90 × 90 image and a centered caption.
//! The Viewbox's Width and Height follow the `Width/Height` slider (20–300,
//! default 200); `Stretch` and `StretchDirection` radio groups switch the
//! fitting mode. Viewbox has no template or animation: every option change
//! relayouts immediately.

use fluent_nsh::{
    controls::{
        BorderSettings, SliderSettings, Stretch, StretchDirection, TextAlignment,
        TextBlockSettings, ViewboxSettings, fluent_border, fluent_radio, fluent_radio_buttons,
        fluent_slider, fluent_text_block, fluent_viewbox,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

const MAX_SIZE: f32 = 300.0;

/// Stand-in for the Gallery's `Slices.png` (90 × 90): a simple slice-of-citrus
/// mark so the specimen does not depend on gallery assets.
const SLICES_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 90 90">
<rect width="90" height="90" fill="#f4f4f4"/>
<circle cx="45" cy="45" r="34" fill="#ffb347"/>
<circle cx="45" cy="45" r="27" fill="#ffd27a"/>
<path d="M45 45 L45 18 M45 45 L68 31 M45 45 L68 59 M45 45 L45 72 M45 45 L22 59 M45 45 L22 31" stroke="#fff7e0" stroke-width="3"/>
<circle cx="45" cy="45" r="5" fill="#fff7e0"/>
</svg>"##;

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(palette.muted)
}

fn swatch(label: &'static str, color: AdaptiveColor) -> impl Element + Styled {
    view().label(label).w(px(40.0)).h(px(10.0)).bg(color)
}

fn gallery_radio<T: Copy + PartialEq + 'static>(
    label: &'static str,
    current: Signal<T>,
    value: T,
) -> fluent_nsh::controls::RadioOption {
    fluent_radio(
        label,
        computed(move || current.get() == value),
        false,
        move || current.set(value),
    )
}

#[component]
fn ViewboxSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "Viewbox",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let size = signal(200.0_f64);
            let stretch = signal(Stretch::Uniform);
            let direction = signal(StretchDirection::Both);

            // The official sample's Border wraps a DarkGray StackPanel with a
            // horizontal row of four 40 × 10 rectangles, the image and the
            // centered "This is text." caption.
            let content = fluent_border(
                BorderSettings::new()
                    .border_brush(AdaptiveColor::rgb(0x808080, 0x808080))
                    .border_thickness_all(15.0_f32),
                view()
                    .flex_col()
                    .bg(AdaptiveColor::rgb(0xA9A9A9, 0xA9A9A9))
                    .child(
                        view()
                            .flex_row()
                            .child(swatch(
                                "Blue rectangle",
                                AdaptiveColor::rgb(0x0000FF, 0x0000FF),
                            ))
                            .child(swatch(
                                "Green rectangle",
                                AdaptiveColor::rgb(0x008000, 0x008000),
                            ))
                            .child(swatch(
                                "Red rectangle",
                                AdaptiveColor::rgb(0xFF0000, 0xFF0000),
                            ))
                            .child(swatch(
                                "Yellow rectangle",
                                AdaptiveColor::rgb(0xFFFF00, 0xFFFF00),
                            )),
                    )
                    .child(
                        image(ImageSrc::svg_markup(SLICES_SVG))
                            .label("Slices image")
                            .w(px(90.0))
                            .h(px(90.0)),
                    )
                    .child(
                        fluent_text_block(
                            "This is text.",
                            TextBlockSettings::new().alignment(TextAlignment::Center),
                        )
                        .w_full(),
                    ),
            );

            let sample = fluent_viewbox(
                ViewboxSettings::new()
                    .stretch(stretch)
                    .stretch_direction(direction),
                content,
            )
            .w(move || px(size.get() as f32))
            .h(move || px(size.get() as f32))
            .self_start();

            let options = view()
                .flex_col()
                .items_start()
                .w(px(200.0))
                .gap(px(12.0))
                .child(fluent_slider(
                    "Width/Height",
                    size,
                    SliderSettings::new()
                        .range(20.0, f64::from(MAX_SIZE))
                        .step(1.0),
                    move |next| size.set(next),
                ))
                .child(fluent_radio_buttons(
                    "Stretch",
                    [
                        gallery_radio("None", stretch, Stretch::None),
                        gallery_radio("Fill", stretch, Stretch::Fill),
                        gallery_radio("Uniform", stretch, Stretch::Uniform),
                        gallery_radio("UniformToFill", stretch, Stretch::UniformToFill),
                    ],
                ))
                .child(fluent_radio_buttons(
                    "StretchDirection",
                    [
                        gallery_radio("UpOnly", direction, StretchDirection::UpOnly),
                        gallery_radio("DownOnly", direction, StretchDirection::DownOnly),
                        gallery_radio("Both", direction, StretchDirection::Both),
                    ],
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
                                text("Viewbox")
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(caption(
                                palette,
                                "Viewbox scales its single child to fit the space it is given; Stretch and StretchDirection choose how.",
                            )),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_start()
                            .gap(px(32.0))
                            // Keep the slider's pointer coordinates stable while the preview resizes.
                            .child(view().w(px(MAX_SIZE)).flex_none().child(sample))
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
        FluentAppRoot::of::<ViewboxSpecimen>(),
        FluentAppOptions {
            title: "Viewbox".to_owned(),
            app_id: "dev.fluent.nsh.showcase.viewbox".to_owned(),
            size: (960, 720),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
