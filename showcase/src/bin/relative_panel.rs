//! The RelativePanel specimen: the WinUI Gallery RelativePanel example.
//!
//! A 300 DIP wide RelativePanel holds 50 × 50 Red, Blue, Green and Yellow
//! rectangles: Blue is `RightOf` Red with an 8 DIP left margin, Green is
//! `AlignRightWithPanel`, and Yellow is centered over Green and `Below` it
//! with an 8 DIP top margin. RelativePanel is a plain panel with no template
//! or animation: the constraints lay out immediately.

use fluent_nsh::{
    controls::{RelativeConstraints, RelativePanelSettings, fluent_relative_panel},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(palette.muted)
}

fn swatch(label: &'static str, color: AdaptiveColor) -> impl Element + Styled {
    view().label(label).w(px(50.0)).h(px(50.0)).bg(color)
}

#[component]
fn RelativePanelSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "RelativePanel",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();

            let sample = fluent_relative_panel(RelativePanelSettings::new(), |panel| {
                panel
                    .child(
                        "red",
                        swatch("Red rectangle", AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                    )
                    .child_with(
                        "blue",
                        RelativeConstraints::new().right_of("red"),
                        swatch("Blue rectangle", AdaptiveColor::rgb(0x0000FF, 0x0000FF))
                            .ml(px(8.0)),
                    )
                    .child(
                        "green",
                        swatch("Green rectangle", AdaptiveColor::rgb(0x008000, 0x008000)),
                    )
                    .align_right_with_panel(true)
                    .child(
                        "yellow",
                        swatch("Yellow rectangle", AdaptiveColor::rgb(0xFFFF00, 0xFFFF00))
                            .mt(px(8.0)),
                    )
                    .align_horizontal_center_with("green")
                    .below("green")
            })
            .label("RelativePanel sample")
            .w(px(300.0));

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
                                text("RelativePanel")
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(caption(
                                palette,
                                "RelativePanel.RightOf, AlignRightWithPanel, AlignHorizontalCenterWith and Below position four 50 × 50 rectangles in a 300 DIP panel.",
                            )),
                    )
                    .child(sample),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<RelativePanelSpecimen>(),
        FluentAppOptions {
            title: "RelativePanel".to_owned(),
            app_id: "dev.fluent.nsh.showcase.relative_panel".to_owned(),
            size: (960, 720),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
