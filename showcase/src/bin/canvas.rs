//! The Canvas specimen: the WinUI Gallery Canvas example.
//!
//! A Gray 140 × 140 Canvas holds four 40 × 40 rectangles. The red rectangle is
//! bound to `Canvas.Left`, `Canvas.Top` and `Canvas.ZIndex` sliders; blue,
//! green and yellow keep fixed positions and ZIndex values so the stacking
//! order can be compared while the red rectangle moves. Canvas has no
//! template or animation: every slider change moves the red rectangle to its
//! new position immediately.

use fluent_nsh::{
    controls::{CanvasSettings, SliderSettings, fluent_canvas, fluent_slider},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(palette.muted)
}

fn swatch(label: &'static str, color: AdaptiveColor) -> impl Element + Styled {
    view().label(label).w(px(40.0)).h(px(40.0)).bg(color)
}

#[component]
fn CanvasSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "Canvas",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let left = signal(0.0_f64);
            let top = signal(0.0_f64);
            let z_index = signal(0.0_f64);

            let red_left: Prop<f32> = computed(move || left.get() as f32).into();
            let red_top: Prop<f32> = computed(move || top.get() as f32).into();
            let red_z: Prop<i32> = computed(move || z_index.get().round() as i32).into();

            let canvas = fluent_canvas(
                CanvasSettings::new().background(AdaptiveColor::rgb(0x808080, 0x808080)),
                |canvas| {
                    // Declaration order is the official sample's: blue z=1,
                    // green z=2, yellow z=3, red bound to the sliders.
                    canvas
                        .child_with_z(
                            20.0_f32,
                            20.0_f32,
                            1_i32,
                            swatch("Blue rectangle", AdaptiveColor::rgb(0x0000FF, 0x0000FF)),
                        )
                        .child_with_z(
                            40.0_f32,
                            40.0_f32,
                            2_i32,
                            swatch("Green rectangle", AdaptiveColor::rgb(0x008000, 0x008000)),
                        )
                        .child_with_z(
                            60.0_f32,
                            60.0_f32,
                            3_i32,
                            swatch("Yellow rectangle", AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)),
                        )
                        .child_with_z(
                            red_left,
                            red_top,
                            red_z,
                            swatch("Red rectangle", AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                        )
                },
            )
            .w(px(140.0))
            .h(px(140.0));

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
                                text("Canvas")
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(caption(
                                palette,
                                "Canvas.Left, Canvas.Top and Canvas.ZIndex move and stack children inside a 140 × 140 panel.",
                            )),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_start()
                            .gap(px(32.0))
                            .child(canvas)
                            .child(
                                view()
                                    .flex_row()
                                    .items_start()
                                    .gap(px(24.0))
                                    .child(
                                        // The vertical slider fills its parent with
                                        // `h_full`, so the 110 DIP box must sit on
                                        // the wrapper; a height on the slider itself
                                        // is overridden and collapses the track.
                                        view().h(px(110.0)).child(fluent_slider(
                                            "Canvas.Top",
                                            top,
                                            SliderSettings::new().range(0.0, 100.0).vertical(),
                                            move |next| top.set(next),
                                        )),
                                    )
                                    .child(
                                        view()
                                            .flex_col()
                                            .gap(px(16.0))
                                            .child(
                                                view().w(px(100.0)).child(fluent_slider(
                                                    "Canvas.Left",
                                                    left,
                                                    SliderSettings::new().range(0.0, 100.0),
                                                    move |next| left.set(next),
                                                )),
                                            )
                                            .child(
                                                view().w(px(100.0)).child(
                                                    fluent_slider(
                                                        "Canvas.ZIndex",
                                                        z_index,
                                                        SliderSettings::new()
                                                            .range(0.0, 4.0)
                                                            .step(1.0),
                                                        move |next| z_index.set(next),
                                                    )
                                                    .optional_label(Prop::bind(move || {
                                                        let current = z_index.get().round() as i32;
                                                        Some(SharedString::from(format!(
                                                            "Canvas.ZIndex value {current} of range 0 to 4"
                                                        )))
                                                    })),
                                                ),
                                            ),
                                    ),
                            ),
                    ),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<CanvasSpecimen>(),
        FluentAppOptions {
            title: "Canvas".to_owned(),
            app_id: "dev.fluent.nsh.showcase.canvas".to_owned(),
            size: (900, 560),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
