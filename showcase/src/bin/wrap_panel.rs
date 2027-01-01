//! The WrapPanel specimen: the WinUI docs WrapPanel example.
//!
//! A 132 × 132 DIP WrapPanel with `ItemSpacing` and `LineSpacing` 4 holds
//! Red (44 × 44), Blue (80 × 44), Green (44 × 44) and Orange (60 × 44). The
//! options switch `Orientation` (Horizontal / Vertical) and `ItemsStretch`
//! (None / Last) live; with `Last`, Orange has no explicit width so it fills
//! the remaining line width. WrapPanel is a Panel, not a Control: it has no
//! template, visual states or animation, so every option change relayouts
//! immediately.

use fluent_nsh::{
    controls::{
        RadioOption, TextBlockSettings, TextWrapping, WrapPanelItemsStretch, WrapPanelOrientation,
        WrapPanelSettings, fluent_radio, fluent_radio_buttons, fluent_text_block,
        fluent_wrap_panel,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::element::Style;
use nsh_core::prelude::*;
use nsh_core::{PropertyValue, StyleKey, StyleValue};

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    fluent_text_block(
        label,
        TextBlockSettings::new()
            .font_size(12.0_f32)
            .wrapping(TextWrapping::Wrap)
            .foreground(palette.muted),
    )
}

fn orientation_radio(
    label: &'static str,
    orientation: Signal<WrapPanelOrientation>,
    option: WrapPanelOrientation,
) -> RadioOption {
    fluent_radio(
        label,
        computed(move || orientation.get() == option),
        false,
        move || orientation.set(option),
    )
}

fn stretch_radio(
    label: &'static str,
    stretch: Signal<WrapPanelItemsStretch>,
    option: WrapPanelItemsStretch,
) -> RadioOption {
    fluent_radio(
        label,
        computed(move || stretch.get() == option),
        false,
        move || stretch.set(option),
    )
}

/// Orange is 60 DIP wide when `ItemsStretch` is `None`; with `Last` it has no
/// explicit width so outer flex-grow fills the remaining line width.
fn orange_width_style(stretch: WrapPanelItemsStretch) -> Style {
    let value = match stretch {
        WrapPanelItemsStretch::None => StyleValue::Number(60.0),
        WrapPanelItemsStretch::Last => StyleValue::Str("auto"),
    };
    let width = StyleKey::Width
        .parse_value(value)
        .unwrap_or(PropertyValue::Default);
    Style::default().with(StyleKey::Width, width)
}

#[component]
fn WrapPanelSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "WrapPanel",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();

            let orientation = signal(WrapPanelOrientation::Horizontal);
            let stretch = signal(WrapPanelItemsStretch::None);

            let sample = fluent_wrap_panel(
                WrapPanelSettings::new()
                    .orientation(orientation)
                    .item_spacing(4.0_f32)
                    .line_spacing(4.0_f32)
                    .items_stretch(stretch),
                |wrap| {
                    wrap.child(
                        view()
                            .label("Red rectangle")
                            .w(px(44.0))
                            .h(px(44.0))
                            .bg(AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                    )
                    .child(
                        view()
                            .label("Blue rectangle")
                            .w(px(80.0))
                            .h(px(44.0))
                            .bg(AdaptiveColor::rgb(0x0000FF, 0x0000FF)),
                    )
                    .child(
                        view()
                            .label("Green rectangle")
                            .w(px(44.0))
                            .h(px(44.0))
                            .bg(AdaptiveColor::rgb(0x008000, 0x008000)),
                    )
                    .child(
                        view()
                            .label("Orange rectangle")
                            .h(px(44.0))
                            .bg(AdaptiveColor::rgb(0xFFA500, 0xFFA500))
                            .state_inline_style(move || orange_width_style(stretch.get())),
                    )
                },
            )
            .label("WrapPanel sample")
            .w(px(132.0))
            .h(px(132.0));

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
                            WrapPanelOrientation::Horizontal,
                        ),
                        orientation_radio("Vertical", orientation, WrapPanelOrientation::Vertical),
                    ],
                ))
                .child(fluent_radio_buttons(
                    "ItemsStretch",
                    [
                        stretch_radio("None", stretch, WrapPanelItemsStretch::None),
                        stretch_radio("Last", stretch, WrapPanelItemsStretch::Last),
                    ],
                ))
                .child(
                    view().w(px(360.0)).child(caption(
                        palette,
                        "ItemSpacing 4 and LineSpacing 4 wrap the four rectangles into two rows: Red + Blue (128 DIP) and Green + Orange. With ItemsStretch None, Orange is 60 DIP wide; with Last it has no explicit width and fills the remaining 84 DIP of its line. In Vertical orientation the same spacing wraps into columns and the 60 DIP Orange column extends past the 132 DIP panel clip.",
                    )),
                );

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
                                text("WrapPanel")
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(view().w_full().child(caption(
                                palette,
                                "Orientation defaults to Horizontal, ItemSpacing and LineSpacing add spacing along and between lines, and ItemsStretch.Last fills the last line; WrapPanel is a Panel with no animation, so changes apply immediately.",
                            ))),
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
        FluentAppRoot::of::<WrapPanelSpecimen>(),
        FluentAppOptions {
            title: "WrapPanel".to_owned(),
            app_id: "dev.fluent.nsh.showcase.wrap_panel".to_owned(),
            size: (900, 560),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
