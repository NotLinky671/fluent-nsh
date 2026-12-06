//! The ToggleSplitButton specimen.
//!
//! WinUI Gallery's toggle-split-button page: a list icon button whose primary
//! half turns list formatting on and off, and whose chevron half chooses
//! between a bulleted list and a Roman-numeral list. The editable source stays
//! plain text; a separate preview shows the formatting without modifying it.

use fluent_nsh::{
    controls::{fluent_menu_item_with_icon, fluent_switch, fluent_toggle_split_button_with},
    form::{FieldOptions, TextareaOptions, fluent_field, fluent_textarea},
    icons::{IconStyle, icon_variant},
    theme::{Appearance, FluentTheme},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::{element::ImageSrc, prelude::*};

const SAMPLE: &str =
    "Using ToggleSplitButton to control bulleted list\nfunctionality in RichEditBox";
const EMPTY_SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'/>";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Marker {
    Bullet,
    Roman,
}

impl Marker {
    fn prefix(self, index: usize) -> String {
        match self {
            Marker::Bullet => "• ".to_owned(),
            Marker::Roman => format!("{}. ", roman(index + 1)),
        }
    }
}

fn roman(mut value: usize) -> String {
    const NUMERALS: [(usize, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    for (amount, numeral) in NUMERALS {
        while value >= amount {
            out.push_str(numeral);
            value -= amount;
        }
    }
    out
}

/// Format a preview from the original text; never parse or rewrite the editor.
fn format_list(text: &str, marker: Marker) -> String {
    let mut preview = String::with_capacity(text.len());
    for (index, line) in text.split_inclusive('\n').enumerate() {
        preview.push_str(&marker.prefix(index));
        preview.push_str(line);
    }
    preview
}

fn marker_item(
    label: &'static str,
    marker: Marker,
    icon: &str,
    selected: Signal<Marker>,
    checked: Signal<bool>,
) -> impl IntoElement {
    let markup = icon_variant(icon, 16, IconStyle::Regular, None)
        .expect("pinned 16 DIP list icon")
        .svg_markup()
        .expect("valid pinned list SVG");
    fluent_menu_item_with_icon(
        label,
        false,
        move || {
            selected.set(marker);
            checked.set(true);
        },
        svg(ImageSrc::svg_markup(&markup)).size(px(16.0)),
    )
}

/// Gallery's symbol follows the chosen list type: List for bullets, Bullets
/// for Roman numerals.
fn content_icon(marker: Signal<Marker>) -> impl IntoElement {
    svg(move || {
        let name = match marker.get() {
            Marker::Bullet => "list",
            Marker::Roman => "text_bullet_list",
        };
        icon_variant(name, 20, IconStyle::Regular, None)
            .and_then(|variant| variant.svg_markup().ok())
            .map_or_else(
                || ImageSrc::svg_markup(EMPTY_SVG),
                |markup| ImageSrc::svg_markup(&markup),
            )
    })
    .size(px(20.0))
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
fn ToggleSplitButtonSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "ToggleSplitButton",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let notes = signal(SAMPLE.to_owned());
            let marker = signal(Marker::Bullet);
            let checked = signal(true);
            let clicks = signal(0_u32);
            let menu = view()
                .flex_col()
                .child(marker_item(
                    "Bulleted list",
                    Marker::Bullet,
                    "text_bullet_list",
                    marker,
                    checked,
                ))
                .child(marker_item(
                    "Roman numerals list",
                    Marker::Roman,
                    "number_symbol",
                    marker,
                    checked,
                ));
            specimen(
                view()
                    .items_start()
                    .gap(px(16.0))
                    .child(fluent_toggle_split_button_with(
                        Prop::bind(|| Some(SharedString::from("Bullets"))),
                        checked,
                        false,
                        None,
                        false,
                        |_| {},
                        move |next| checked.set(next),
                        move || clicks.update(|count| *count += 1),
                        content_icon(marker),
                        menu,
                    ))
                    .child(
                        text("Using ToggleSplitButton to control bulleted list functionality in RichEditBox.")
                            .text_size(px(14.0))
                            .text_color(palette.muted),
                    )
                    .child(fluent_field(
                        "Text entry",
                        FieldOptions::default(),
                        move |field| {
                            fluent_textarea(
                                field,
                                notes,
                                TextareaOptions {
                                    placeholder: "Type a list",
                                    ..Default::default()
                                },
                            )
                        },
                    ))
                    .child(
                        view()
                            .style_when(move || !checked.get(), |style| style.hidden().invisible())
                            .child(text("List preview").text_color(palette.muted))
                            .child(
                                text(move || {
                                    if checked.get() {
                                        notes.with(|source| format_list(source, marker.get()))
                                    } else {
                                        String::new()
                                    }
                                })
                                .text_color(palette.ink),
                            ),
                    )
                    .child(
                        text(move || {
                            let (state, style) = if checked.get() {
                                let style = match marker.get() {
                                    Marker::Bullet => "bulleted list",
                                    Marker::Roman => "Roman-numeral list",
                                };
                                ("checked", style)
                            } else {
                                ("unchecked", "no list")
                            };
                            format!("ToggleSplitButton: {state}, {style}.")
                        })
                        .text_size(px(14.0))
                        .text_color(palette.muted),
                    )
                    .child(
                        text(move || format!("Primary clicks: {}.", clicks.get()))
                            .text_size(px(14.0))
                            .text_color(palette.muted),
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
        FluentAppRoot::of::<ToggleSplitButtonSpecimen>(),
        FluentAppOptions {
            title: "ToggleSplitButton".to_owned(),
            app_id: "dev.fluent.nsh.showcase.toggle-split-button".to_owned(),
            size: (900, 640),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_preview_preserves_literal_markers_and_line_endings() {
        let source = "mix. notes\r\n• literal\r\n\r\n\t中文\n";
        assert_eq!(
            format_list(source, Marker::Bullet),
            "• mix. notes\r\n• • literal\r\n• \r\n• \t中文\n"
        );
        assert_eq!(
            format_list(source, Marker::Roman),
            "i. mix. notes\r\nii. • literal\r\niii. \r\niv. \t中文\n"
        );
        assert_eq!(format_list("", Marker::Roman), "");
    }
}
