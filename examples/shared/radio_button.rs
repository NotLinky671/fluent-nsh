//! The two RadioButton examples from WinUI Gallery, shared by the Gallery and
//! the standalone specimen. These are consumers of the public Fluent APIs.

use fluent_nsh::{
    controls::{fluent_radio, fluent_radio_buttons, fluent_radio_buttons_row},
    theme::Palette,
};
use nsh_core::prelude::*;

pub fn options(palette: Palette) -> impl IntoElement {
    let selected = signal(None);
    let option = |label| {
        fluent_radio(
            label,
            computed(move || selected.get() == Some(label)),
            false,
            move || selected.set(Some(label)),
        )
    };
    view()
        .gap_2()
        .child(fluent_radio_buttons(
            "Options:",
            [option("Option 1"), option("Option 2"), option("Option 3")],
        ))
        .child(
            text(move || match selected.get() {
                Some(label) => format!("You selected {label}"),
                None => "Select an option.".to_owned(),
            })
            .text_size(px(14.0))
            .text_color(palette.ink),
        )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Colour {
    Green,
    Yellow,
    White,
}

impl Colour {
    const ALL: [Self; 3] = [Self::Green, Self::Yellow, Self::White];

    fn label(self) -> &'static str {
        match self {
            Self::Green => "Green",
            Self::Yellow => "Yellow",
            Self::White => "White",
        }
    }

    fn fill(self) -> AdaptiveColor {
        solid(match self {
            Self::Green => 0x00_80_00,
            Self::Yellow => 0xff_ff_00,
            Self::White => 0xff_ff_ff,
        })
    }

    fn stroke(self) -> AdaptiveColor {
        solid(match self {
            Self::Green => 0x00_64_00,
            Self::Yellow => 0xff_d7_00,
            Self::White => 0xff_ff_ff,
        })
    }
}

fn solid(rgb: u32) -> AdaptiveColor {
    AdaptiveColor::rgb(rgb, rgb)
}

pub fn colours() -> impl IntoElement {
    // The XAML preview starts white with a gold border even though the first
    // Background option is selected. Only a later user selection changes it.
    let background = signal(None);
    let border = signal(Colour::Yellow);
    let background_options = Colour::ALL.map(|colour| {
        fluent_radio(
            colour.label(),
            computed(move || background.get().unwrap_or(Colour::Green) == colour),
            false,
            move || background.set(Some(colour)),
        )
    });
    let border_options = Colour::ALL.map(|colour| {
        fluent_radio(
            colour.label(),
            computed(move || border.get() == colour),
            false,
            move || border.set(colour),
        )
    });
    view()
        .w_full()
        .child(fluent_radio_buttons_row("Background", background_options))
        .child(fluent_radio_buttons_row("Border", border_options))
        .child(
            view()
                .w_full()
                .h(px(50.0))
                .my(px(10.0))
                .border(px(10.0))
                .border_color(move || border.get().stroke())
                .bg(move || background.get().unwrap_or(Colour::White).fill())
                .role(AccessibilityRole::Group)
                .label("Color preview"),
        )
}
