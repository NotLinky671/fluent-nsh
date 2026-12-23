//! The TextBox specimen.
//!
//! The page reproduces the four examples on WinUI Gallery's TextBox page: a
//! plain field, a header with placeholder text, a read-only field with custom
//! typography and a multi-line field with spell checking and a custom selection
//! highlight. `--probe` swaps the page for the deterministic fixture the native
//! smoke test drives, including reactive props.

use fluent_nsh::{
    controls::{
        ButtonAppearance, FontStyle, TextBoxSettings, fluent_button, fluent_text_box,
        fluent_toggle_switch,
    },
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

fn title(text: &'static str) -> Prop<Option<SharedString>> {
    Prop::bind(move || Some(SharedString::from(text)))
}

fn none() -> Prop<Option<SharedString>> {
    Prop::bind(|| None::<SharedString>)
}

/// WinUI Gallery's sample description above one example.
fn example(
    palette: Palette,
    description: &'static str,
    field: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .child(
            text(move || description.to_owned())
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || palette.ink),
        )
        .child(field)
}

fn gallery(palette: Palette) -> impl IntoElement {
    let simple = signal(String::new());
    let named = signal(String::new());
    let read_only = signal("I am super excited to be here!".to_owned());
    let multiline = signal(String::new());

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(28.0))
        .child(example(
            palette,
            "A simple TextBox.",
            fluent_text_box(none(), simple, TextBoxSettings::new(), move |next| {
                simple.set(next.to_string())
            }),
        ))
        .child(example(
            palette,
            "A TextBox with a header and placeholder text.",
            fluent_text_box(
                title("Enter your name:"),
                named,
                TextBoxSettings::new().placeholder("Name"),
                move |next| named.set(next.to_string()),
            ),
        ))
        .child(example(
            palette,
            "A read-only TextBox with various properties set.",
            fluent_text_box(
                none(),
                read_only,
                TextBoxSettings::new()
                    .readonly(true)
                    .font_family("Arial")
                    .font_size(24.0)
                    .font_style(FontStyle::Italic)
                    .character_spacing(200.0)
                    .foreground(AdaptiveColor::rgb(0x5178be, 0x5178be)),
                move |next| read_only.set(next.to_string()),
            ),
        ))
        .child(example(
            palette,
            "A multi-line TextBox with spell checking and custom selection highlight color.",
            fluent_text_box(
                none(),
                multiline,
                TextBoxSettings::new()
                    .multiline(true)
                    .spell_check(true)
                    .selection_color(color(AdaptiveColor::rgb(0x008000, 0x008000)))
                    .min_width(400.0),
                move |next| multiline.set(next.to_string()),
            ),
        ))
}

fn action(label: &'static str, run: impl Fn() + 'static) -> impl IntoElement {
    fluent_button(label, ButtonAppearance::Default, false, run)
}

fn probe_page(palette: Palette) -> View {
    let default = signal(String::new());
    let default_calls = signal(0_u32);
    let reactive = signal("Reactive seed".to_owned());
    let reactive_calls = signal(0_u32);
    let react_disabled = signal(false);
    let react_readonly = signal(false);
    let react_spell = signal(true);
    let react_size = signal(14.0_f32);
    let max = signal(0_u32);
    let reactive_width = signal(320.0_f32);
    let multi = signal("First line\nSecond line\nThird line".to_owned());

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(20.0))
        .child(example(
            palette,
            "Default",
            fluent_text_box(
                title("Default"),
                default,
                TextBoxSettings::new().placeholder("Type here"),
                move |next| {
                    default_calls.set(default_calls.get() + 1);
                    default.set(next.to_string());
                },
            ),
        ))
        .child(
            view()
                .w(px(340.0))
                .flex_col()
                .items_start()
                .gap(px(8.0))
                .child(
                    view()
                        .w(move || px(reactive_width.get()))
                        .child(fluent_text_box(
                            title("Reactive"),
                            reactive,
                            TextBoxSettings::new()
                                .placeholder("Reactive")
                                .disabled(react_disabled)
                                .readonly(react_readonly)
                                .spell_check(react_spell)
                                .font_size(react_size)
                                .max_length(max),
                            move |next| {
                                reactive_calls.set(reactive_calls.get() + 1);
                                reactive.set(next.to_string());
                            },
                        )),
                )
                .child(
                    text(move || {
                        format!(
                            "reactive calls = {}, length = {}, disabled = {}, readonly = {}, spell = {}, size = {:.0}, max = {}, width = {:.0}",
                            reactive_calls.get(),
                            reactive.get().chars().count(),
                            react_disabled.get(),
                            react_readonly.get(),
                            react_spell.get(),
                            react_size.get(),
                            max.get(),
                            reactive_width.get()
                        )
                    })
                    .text_size(px(14.0))
                    .text_color(move || palette.ink),
                )
                .child(
                    text(move || {
                        format!(
                            "default calls = {}, length = {}",
                            default_calls.get(),
                            default.get().chars().count()
                        )
                    })
                    .text_size(px(14.0))
                    .text_color(move || palette.ink),
                ),
        )
        .child(example(
            palette,
            "Multiline",
            fluent_text_box(
                title("Multiline"),
                multi,
                TextBoxSettings::new().multiline(true).min_width(400.0),
                move |next| multi.set(next.to_string()),
            ),
        ))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(8.0))
                .child(action("Set reactive value", move || {
                    reactive.set("Programmatic".to_owned())
                }))
                .child(action("Clear reactive", move || reactive.set(String::new())))
                .child(action("Disable reactive", move || react_disabled.set(true)))
                .child(action("Enable reactive", move || react_disabled.set(false)))
                .child(action("Read-only on", move || react_readonly.set(true)))
                .child(action("Read-only off", move || react_readonly.set(false)))
                .child(action("Spell check off", move || react_spell.set(false)))
                .child(action("Spell check on", move || react_spell.set(true)))
                .child(action("Font 24", move || react_size.set(24.0)))
                .child(action("Font 14", move || react_size.set(14.0)))
                .child(action("Max 5", move || max.set(5)))
                .child(action("Unlimited", move || max.set(0)))
                .child(action("Narrow", move || reactive_width.set(64.0)))
                .child(action("Widen", move || reactive_width.set(320.0))),
        )
}

#[component]
fn TextBoxSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "TextBox",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            if std::env::args().any(|arg| arg == "--probe") {
                return specimen(probe_page(palette)).into_element();
            }
            let dark = computed(move || appearance.get() == Appearance::Dark);
            let theme_switch = fluent_toggle_switch(
                Prop::bind(|| Some(SharedString::from("Dark theme"))),
                dark,
                palette.high_contrast,
                move |checked| {
                    appearance.set(if checked {
                        Appearance::Dark
                    } else {
                        Appearance::Light
                    });
                },
            );
            specimen(
                view()
                    .flex_col()
                    .gap(px(24.0))
                    .child(theme_switch)
                    .child(gallery(palette)),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<TextBoxSpecimen>(),
        FluentAppOptions {
            title: "TextBox".to_owned(),
            app_id: "dev.fluent.nsh.showcase.text-box".to_owned(),
            size: (760, 720),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
