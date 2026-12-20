//! A controlled native editor. The specimen owns the F2 shortcut and callback readouts.

use fluent_nsh::{
    TextInputOptions, text_input_with_focus,
    theme::FluentTheme,
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::{keymap::When, prelude::*};

fn editor() -> impl IntoElement {
    let palette = FluentTheme::current().palette();
    let value = signal(String::from("A😀Z"));
    let masked = signal(false);
    let focused = signal(None::<bool>);
    let selection = signal(String::from("Selection (UTF-16): none"));
    let submissions = signal(0_u32);
    let receipt = signal(String::from("Submissions: 0"));

    effect(move || {
        on_key_with(
            "f2",
            KeyOptions {
                when: When::Always,
                repeat: false,
                ..Default::default()
            },
            move |_| {
                if let Some(current) = focused.get_untracked() {
                    masked.set(!current);
                }
            },
        );
    });

    view()
        .flex_col()
        .gap(px(12.0))
        .child(
            text("TextInput")
                .text_size(px(28.0))
                .text_color(palette.ink),
        )
        .child(
            text("Press F2 in the editor to hide or show text. Press Enter to submit.")
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
        .child(text_input_with_focus(
            "Sample text",
            "Type a sample",
            value,
            TextInputOptions {
                masked: masked.into(),
                ..Default::default()
            },
            focused,
            move |(start, end)| selection.set(format!("Selection (UTF-16): {start}..{end}")),
            move |submitted| {
                // Never echo the submitted text in a second accessible node.
                submissions.update(|count| *count += 1);
                let count = submissions.get_untracked();
                let result = if submitted == value.get_untracked() {
                    "matches editor"
                } else {
                    "does not match editor"
                };
                receipt.set(format!("Submissions: {count} ({result})"));
            },
        ))
        .child(text(move || selection.get()).text_color(palette.ink))
        .child(text(move || receipt.get()).text_color(palette.ink))
}

#[component]
fn TextInputSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "TextInput",
        FluentWindowOptions::default(),
        specimen_theme(),
        || specimen(editor()),
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<TextInputSpecimen>(),
        FluentAppOptions {
            title: "TextInput".to_owned(),
            app_id: "dev.fluent.nsh.showcase.text-input".to_owned(),
            size: (560, 340),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
