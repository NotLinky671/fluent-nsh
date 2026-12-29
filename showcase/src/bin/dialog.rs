//! The caller hides background semantics and distinguishes requests from actual focus.
use fluent_nsh::{
    ContentDialogButton, DialogSettings,
    controls::{ButtonAppearance, fluent_button},
    fluent_dialog_with_focus_return, fluent_dialog_with_settings,
    theme::FluentTheme,
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

#[component]
fn DialogSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "Dialog",
        FluentWindowOptions::default(),
        specimen_theme(),
        || {
            let theme = FluentTheme::current();
            let palette = theme.palette();
            let trigger = element_ref();
            let editor = element_ref();
            let no_default_trigger = element_ref();
            let open = signal(false);
            let no_default_open = signal(false);
            let requests = signal(0);
            let returned = signal(0);
            let published = signal(0);
            let no_default_saved = signal(0);
            let edits = signal(0);
            let has = |flag: &str| std::env::args_os().any(|arg| arg == flag);
            let disable = has("--disable");
            let hide = has("--hide");
            let remove = has("--remove");
            let redirect = has("--redirect");
            let handoff = has("--handoff");
            let reopen = has("--reopen");
            let awaiting = signal(false);
            trigger.on_focus_in(move || {
                if awaiting.get() && !open.get() {
                    awaiting.set(false);
                    returned.update(|n| *n += 1);
                }
            });
            if reopen {
                let pending = signal(true);
                effect(move || {
                    if !open.get() && published.get() == 1 && pending.get() {
                        pending.set(false);
                        after_answer(move || open.set(true));
                    }
                });
            }
            let background = view()
                .accessibility_elements_hidden(move || open.get() || no_default_open.get())
                .child(
                    view()
                        .role(AccessibilityRole::Summary)
                        .accessibility_live_region(|| nsh_core::LiveRegion::Polite)
                        .label(move || {
                            if requests.get() > 0 && !open.get() {
                                "Dialog closed"
                            } else {
                                ""
                            }
                        }),
                )
                .gap_4()
                .items_start()
                .child(
                    text("Draft release")
                        .text_color(palette.ink)
                        .text_size(px(22.0)),
                )
                .child(when(
                    move || !remove || published.get() == 0,
                    move || {
                        view()
                            .style_when(
                                move || hide && published.get() > 0,
                                |s| s.hidden().invisible(),
                            )
                            .child(
                                fluent_button(
                                    "Open dialog",
                                    ButtonAppearance::Accent,
                                    Prop::bind(move || disable && published.get() > 0),
                                    move || {
                                        awaiting.set(true);
                                        open.set(true);
                                    },
                                )
                                .element_ref(&trigger),
                            )
                    },
                ))
                .child(
                    fluent_button("Edit draft", ButtonAppearance::Default, false, move || {
                        edits.set(edits.get() + 1)
                    })
                    .element_ref(&editor),
                )
                .child(
                    fluent_button(
                        "Open without default action",
                        ButtonAppearance::Default,
                        false,
                        move || no_default_open.set(true),
                    )
                    .element_ref(&no_default_trigger),
                )
                .child(
                    text(move || {
                        format!("Published: {} / Edits: {}", published.get(), edits.get())
                    })
                    .text_color(palette.ink),
                )
                .child(
                    text(move || format!("Saved without default: {}", no_default_saved.get()))
                        .text_color(palette.ink),
                )
                .child(
                    text(move || {
                        format!("Requests: {} / Returns: {}", requests.get(), returned.get())
                    })
                    .text_color(palette.ink),
                )
                .child(
                    text(move || {
                        String::from(if theme.reduced_motion() {
                            "Reduced motion"
                        } else {
                            "Full motion"
                        })
                    })
                    .text_color(palette.muted),
                );
            view()
                .size_full()
                .child(specimen(background))
                .child(fluent_dialog_with_focus_return(
                    open,
                    "Publish draft?",
                    "This is a local preview. Nothing will be sent.",
                    "Publish",
                    trigger,
                    move || {
                        published.update(|n| *n += 1);
                        if redirect {
                            editor.focus();
                        }
                    },
                    move || {
                        requests.update(|n| *n += 1);
                        if handoff {
                            editor.focus();
                        }
                    },
                ))
                .child(fluent_dialog_with_settings(
                    no_default_open,
                    "No default action",
                    "Neither command is the default button: both use the Default style, and initial focus goes to the first command.",
                    DialogSettings::new()
                        .primary("Save")
                        .close("Cancel")
                        .default_button(ContentDialogButton::None),
                    no_default_trigger,
                    move || no_default_saved.update(|n| *n += 1),
                    || {},
                ))
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<DialogSpecimen>(),
        FluentAppOptions {
            title: "Dialog".to_owned(),
            app_id: "dev.fluent.nsh.showcase.dialog".to_owned(),
            size: (720, 520),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
