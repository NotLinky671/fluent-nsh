//! The ToggleSplitButton specimen.
//!
//! WinUI Gallery's toggle-split-button page: a list icon button whose primary
//! half turns list formatting on and off in the editor, and whose chevron half
//! chooses between a bulleted list and a Roman-numeral list.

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

/// Strip a leading bullet or Roman-numeral marker, leaving user text alone.
fn strip_line(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix("• ") {
        return rest;
    }
    if let Some(dot) = line.find(". ") {
        let head = &line[..dot];
        if !head.is_empty() && head.chars().all(|character| "ivxlcdm".contains(character)) {
            return &line[dot + 2..];
        }
    }
    line
}

/// Reapply the marker for the chosen list style. The editor is plain text, so
/// the sample mirrors the rich editor's list formatting with prefixes.
fn format_list(text: &str, marker: Marker) -> String {
    text.lines()
        .enumerate()
        .map(|(index, line)| format!("{}{}", marker.prefix(index), strip_line(line)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn unformat_list(text: &str) -> String {
    text.lines().map(strip_line).collect::<Vec<_>>().join("\n")
}

fn marker_item(
    label: &'static str,
    marker: Marker,
    icon: &str,
    notes: Signal<String>,
    selected: Signal<Marker>,
    checked: Signal<bool>,
    applied: Signal<Option<Marker>>,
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
            applied.set(Some(marker));
            notes.update(|text| *text = format_list(text, marker));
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
            let applied = signal(Some(Marker::Bullet));
            let checked = signal(true);
            let menu = {
                let mut menu = view().flex_col();
                menu = menu
                    .child(marker_item(
                        "Bulleted list",
                        Marker::Bullet,
                        "text_bullet_list",
                        notes,
                        marker,
                        checked,
                        applied,
                    ))
                    .child(marker_item(
                        "Roman numerals list",
                        Marker::Roman,
                        "number_symbol",
                        notes,
                        marker,
                        checked,
                        applied,
                    ));
                menu
            };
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
                        move |next| {
                            checked.set(next);
                            if next {
                                let style = marker.get_untracked();
                                applied.set(Some(style));
                                notes.update(|text| *text = format_list(text, style));
                            } else {
                                applied.set(None);
                                notes.update(|text| *text = unformat_list(text));
                            }
                        },
                        || {},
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
                        text(move || {
                            let state = if checked.get() { "checked" } else { "unchecked" };
                            let style = match applied.get() {
                                Some(Marker::Bullet) => "bulleted list",
                                Some(Marker::Roman) => "Roman-numeral list",
                                None => "no list",
                            };
                            format!("ToggleSplitButton: {state}, {style}.")
                        })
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
