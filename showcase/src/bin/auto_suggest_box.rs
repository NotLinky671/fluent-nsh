//! The AutoSuggestBox specimen.
//!
//! WinUI Gallery's AutoSuggestBox page: a basic box over the cat breeds, and a
//! search box over the gallery's controls that reveals the chosen control.

use fluent_nsh::{
    controls::{
        AutoSuggestBoxOptions, AutoSuggestItem, AutoSuggestSubmission, fluent_auto_suggest_box,
    },
    icons::{IconStyle, icon_variant},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::element::ImageSrc;
use nsh_core::keymap::When;
use nsh_core::prelude::*;

const CATS: [&str; 97] = [
    "Abyssinian",
    "Aegean",
    "American Bobtail",
    "American Curl",
    "American Ringtail",
    "American Shorthair",
    "American Wirehair",
    "Aphrodite Giant",
    "Arabian Mau",
    "Asian cat",
    "Asian Semi-longhair",
    "Australian Mist",
    "Balinese",
    "Bambino",
    "Bengal",
    "Birman",
    "Brazilian Shorthair",
    "British Longhair",
    "British Shorthair",
    "Burmese",
    "Burmilla",
    "California Spangled",
    "Chantilly-Tiffany",
    "Chartreux",
    "Chausie",
    "Colorpoint Shorthair",
    "Cornish Rex",
    "Cymric",
    "Cyprus",
    "Devon Rex",
    "Donskoy",
    "Dragon Li",
    "Dwelf",
    "Egyptian Mau",
    "European Shorthair",
    "Exotic Shorthair",
    "Foldex",
    "German Rex",
    "Havana Brown",
    "Highlander",
    "Himalayan",
    "Japanese Bobtail",
    "Javanese",
    "Kanaani",
    "Khao Manee",
    "Kinkalow",
    "Korat",
    "Korean Bobtail",
    "Korn Ja",
    "Kurilian Bobtail",
    "Lambkin",
    "LaPerm",
    "Lykoi",
    "Maine Coon",
    "Manx",
    "Mekong Bobtail",
    "Minskin",
    "Napoleon",
    "Munchkin",
    "Nebelung",
    "Norwegian Forest Cat",
    "Ocicat",
    "Ojos Azules",
    "Oregon Rex",
    "Persian (modern)",
    "Persian (traditional)",
    "Peterbald",
    "Pixie-bob",
    "Ragamuffin",
    "Ragdoll",
    "Raas",
    "Russian Blue",
    "Russian White",
    "Sam Sawet",
    "Savannah",
    "Scottish Fold",
    "Selkirk Rex",
    "Serengeti",
    "Serrade Petit",
    "Siamese",
    "Siberian or´Siberian Forest Cat",
    "Singapura",
    "Snowshoe",
    "Sokoke",
    "Somali",
    "Sphynx",
    "Suphalak",
    "Thai",
    "Thai Lilac",
    "Tonkinese",
    "Toyger",
    "Turkish Angora",
    "Turkish Van",
    "Turkish Vankedisi",
    "Ukrainian Levkoy",
    "Wila Krungthep",
    "York Chocolate",
];

struct ControlEntry {
    title: &'static str,
    subtitle: &'static str,
    icon: &'static str,
}

const CONTROLS: [ControlEntry; 10] = [
    ControlEntry {
        title: "AutoSuggestBox",
        subtitle: "A text box that shows suggestions as the user types.",
        icon: "textbox",
    },
    ControlEntry {
        title: "Button",
        subtitle: "A control that responds to user input.",
        icon: "button",
    },
    ControlEntry {
        title: "CalendarView",
        subtitle: "A calendar control that lets a user pick a date.",
        icon: "calendar",
    },
    ControlEntry {
        title: "CheckBox",
        subtitle: "A control that a user can select or clear.",
        icon: "checkbox_checked",
    },
    ControlEntry {
        title: "ColorPicker",
        subtitle: "A control that lets a user pick a color.",
        icon: "color",
    },
    ControlEntry {
        title: "ComboBox",
        subtitle: "A drop-down list of items.",
        icon: "chevron_down",
    },
    ControlEntry {
        title: "NavigationView",
        subtitle: "A control that provides top-level navigation.",
        icon: "navigation",
    },
    ControlEntry {
        title: "Slider",
        subtitle: "A control that selects a value from a range.",
        icon: "settings",
    },
    ControlEntry {
        title: "TextBox",
        subtitle: "A control that lets a user enter text.",
        icon: "textbox",
    },
    ControlEntry {
        title: "ToggleSwitch",
        subtitle: "A switch that a user can turn on or off.",
        icon: "toggle_right",
    },
];

fn glyph(name: &str, size: u16) -> Option<ImageSrc> {
    icon_variant(name, size, IconStyle::Regular, None)
        .and_then(|variant| variant.svg_markup().ok())
        .map(|markup| ImageSrc::svg_markup(&markup))
}

fn cat_suggestions(query: &str) -> Vec<AutoSuggestItem> {
    let query = query.to_lowercase();
    let tokens: Vec<&str> = query.split(' ').filter(|token| !token.is_empty()).collect();
    let mut matches: Vec<AutoSuggestItem> = CATS
        .iter()
        .filter(|cat| {
            let cat = cat.to_lowercase();
            tokens.iter().all(|token| cat.contains(token))
        })
        .map(|cat| AutoSuggestItem::new(*cat))
        .collect();
    if matches.is_empty() {
        matches.push(AutoSuggestItem::new("No results found").disabled(true));
    }
    matches
}

fn control_index(title: &str) -> Option<usize> {
    CONTROLS.iter().position(|entry| entry.title == title)
}

fn control_suggestions(query: &str) -> Vec<AutoSuggestItem> {
    let query = query.to_lowercase();
    let tokens: Vec<&str> = query.split(' ').filter(|token| !token.is_empty()).collect();
    let mut matches: Vec<&ControlEntry> = CONTROLS
        .iter()
        .filter(|entry| {
            let title = entry.title.to_lowercase();
            tokens.iter().all(|token| title.contains(token))
        })
        .collect();
    matches.sort_by(|left, right| {
        let left_starts = left.title.to_lowercase().starts_with(&query);
        let right_starts = right.title.to_lowercase().starts_with(&query);
        right_starts
            .cmp(&left_starts)
            .then_with(|| left.title.cmp(right.title))
    });
    let mut items: Vec<AutoSuggestItem> = matches
        .iter()
        .map(|entry| AutoSuggestItem::new(entry.title))
        .collect();
    if items.is_empty() {
        items.push(AutoSuggestItem::new("No results found").disabled(true));
    }
    items
}

/// The gallery's first case: the chosen cat is written beside the field.
fn basic_sample(palette: Palette) -> impl IntoElement {
    let query_text = signal(String::new());
    let suggestions = signal(Vec::new());
    let chosen = signal(None::<SharedString>);
    view()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .child(view().w(px(300.0)).child(fluent_auto_suggest_box(
            query_text,
            suggestions,
            AutoSuggestBoxOptions::new("", "Type a cat breed"),
            move |query| suggestions.set(cat_suggestions(&query)),
            move |item| chosen.set(Some(item)),
            |_| {},
        )))
        .child(
            text(move || {
                chosen
                    .get()
                    .map(|chosen| chosen.to_string())
                    .unwrap_or_default()
            })
            .text_size(px(14.0))
            .text_color(palette.ink),
        )
}

/// The gallery's second case: submitting a query reveals the control.
fn search_sample(palette: Palette) -> impl IntoElement {
    let query_text = signal(String::new());
    let suggestions = signal(Vec::new());
    let details = signal(None::<usize>);
    view()
        .flex_col()
        .gap(px(8.0))
        .child(view().w(px(300.0)).child(fluent_auto_suggest_box(
            query_text,
            suggestions,
            AutoSuggestBoxOptions {
                query_icon: glyph("search", 12),
                disabled: false.into(),
                ..AutoSuggestBoxOptions::new("", "Type a control name")
            },
            move |query| suggestions.set(control_suggestions(&query)),
            |_| {},
            move |submission: AutoSuggestSubmission| {
                let title = submission.chosen.clone().unwrap_or(submission.text);
                if title.is_empty() {
                    return;
                }
                let chosen = control_index(&title).or_else(|| {
                    control_suggestions(&title)
                        .first()
                        .filter(|item| !item.disabled)
                        .and_then(|item| control_index(&item.text))
                });
                details.set(chosen);
            },
        )))
        .child(when(
            move || details.get().is_some(),
            move || {
                let details = details;
                let entry = &CONTROLS[details.get().unwrap_or_default()];
                view()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(8.0))
                    .child(
                        view()
                            .w(px(75.0))
                            .h(px(75.0))
                            .flex_none()
                            .rounded(px(4.0))
                            .bg(palette.subtle_fill_hover)
                            .flex()
                            .items_center()
                            .justify_center()
                            .children(glyph(entry.icon, 20).map(|icon| {
                                svg(icon)
                                    .size(px(32.0))
                                    .text_color(palette.muted)
                                    .accessibility_elements_hidden(true)
                            })),
                    )
                    .child(
                        view()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                text(entry.title)
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(
                                text(entry.subtitle)
                                    .max_w(px(300.0))
                                    .text_size(px(12.0))
                                    .text_color(palette.muted),
                            ),
                    )
            },
        ))
}

fn suggestion_update_fixture() -> impl IntoElement {
    let query_text = signal(String::new());
    let suggestions = signal(Vec::new());
    let disabled = signal(false);
    let submitted = signal(String::new());
    let disabled_beta = || AutoSuggestItem::new("Beta").disabled(true);

    // Change the caller's data without moving focus out of the input.
    effect(move || {
        let options = KeyOptions {
            when: When::Always,
            ..Default::default()
        };
        on_key_with("f2", options, move |_| {
            suggestions.set(vec![disabled_beta(), AutoSuggestItem::new("Alpha")]);
        });
        on_key_with("f3", options, move |_| {
            suggestions.set(vec![disabled_beta()])
        });
        on_key_with("f4", options, move |_| {
            let mut beta = AutoSuggestItem::new("Beta").with_description("Updated details");
            beta.icon = glyph("search", 20);
            suggestions.set(vec![beta]);
        });
        on_key_with("f5", options, move |_| disabled.set(true));
    });

    view()
        .flex_col()
        .gap(px(8.0))
        .child(view().w(px(300.0)).child(fluent_auto_suggest_box(
            query_text,
            suggestions,
            AutoSuggestBoxOptions {
                disabled: disabled.into(),
                query_icon: glyph("search", 12),
                ..AutoSuggestBoxOptions::new("", "Suggestion updates")
            },
            move |_| suggestions.set(vec![AutoSuggestItem::new("Alpha"), disabled_beta()]),
            |_| {},
            move |submission| {
                submitted.set(match submission.chosen {
                    Some(chosen) => format!("Chosen {chosen}"),
                    None => format!("Query {}", submission.text),
                });
            },
        )))
        .child(text(move || submitted.get()))
}

fn section(header: &'static str, body: impl IntoElement) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(12.0))
        .child(
            text(header)
                .text_size(px(16.0))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(body)
}

#[component]
fn AutoSuggestBoxSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "AutoSuggestBox",
        FluentWindowOptions::default(),
        theme,
        || {
            let palette = FluentTheme::current().palette();
            if std::env::args_os().any(|arg| arg == "--verify-suggestion-updates") {
                return specimen(suggestion_update_fixture()).into_element();
            }
            specimen(
                view()
                    .flex_col()
                    .gap(px(24.0))
                    .child(
                        view()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                text("AutoSuggestBox")
                                    .text_size(px(28.0))
                                    .text_color(palette.ink),
                            )
                            .child(
                                text(
                                    "A text box that shows suggestions as the user \
                                     types, and an optional query button.",
                                )
                                .text_size(px(14.0))
                                .text_color(palette.muted),
                            ),
                    )
                    .child(section("A basic autosuggest box.", basic_sample(palette)))
                    .child(section(
                        "An AutoSuggestBox that provides a SearchBox experience.",
                        search_sample(palette),
                    )),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<AutoSuggestBoxSpecimen>(),
        FluentAppOptions {
            title: "AutoSuggestBox".to_owned(),
            app_id: "dev.fluent.nsh.showcase.auto-suggest-box".to_owned(),
            size: (720, 900),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
