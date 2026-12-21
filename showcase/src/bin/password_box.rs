//! The PasswordBox specimen.
//!
//! The first page shows the field in isolation: a quiet two-column gallery
//! (titled, empty, peek, hidden, visible, limit and disabled). `--probe` swaps
//! the page for the deterministic fixture `scripts/windows/smoke_password_box.py`
//! drives, including reactive props and a rejecting caller.

use fluent_nsh::{
    controls::{
        ButtonAppearance, PasswordBoxSettings, PasswordRevealMode, fluent_button,
        fluent_password_box, fluent_toggle_switch,
    },
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

fn title(text: &'static str) -> Prop<Option<SharedString>> {
    Prop::bind(move || Some(SharedString::from(text)))
}

fn example(
    palette: Palette,
    field: impl IntoElement,
    readout: impl Fn() -> String + Copy + 'static,
) -> impl IntoElement {
    view()
        .w(px(300.0))
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .child(field)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    text("Output")
                        .text_size(px(12.0))
                        .text_color(move || palette.muted),
                )
                .child(
                    text(readout)
                        .text_size(px(14.0))
                        .text_color(move || palette.ink),
                ),
        )
}

fn row(left: impl IntoElement, right: impl IntoElement) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_start()
        .gap(px(48.0))
        .child(left)
        .child(right)
}

fn gallery(palette: Palette) -> impl IntoElement {
    let default = signal(String::new());
    let empty = signal(String::new());
    let hidden = signal("Hidden demo".to_owned());
    let visible = signal("Visible demo".to_owned());
    let limited = signal(String::new());
    let disabled = signal("Protected".to_owned());

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(28.0))
        .child(row(
            example(
                palette,
                fluent_password_box(
                    title("PasswordBox"),
                    default,
                    PasswordBoxSettings::new().placeholder("Enter your password"),
                    move |next| default.set(next.to_string()),
                ),
                move || format!("Password length = {}", default.get().chars().count()),
            ),
            example(
                palette,
                fluent_password_box(
                    Prop::bind(|| None::<SharedString>),
                    empty,
                    PasswordBoxSettings::new().placeholder("No header"),
                    move |next| empty.set(next.to_string()),
                ),
                move || format!("Password length = {}", empty.get().chars().count()),
            ),
        ))
        .child(row(
            example(
                palette,
                fluent_password_box(
                    title("Hidden"),
                    hidden,
                    PasswordBoxSettings::new().reveal_mode(PasswordRevealMode::Hidden),
                    move |next| hidden.set(next.to_string()),
                ),
                move || format!("Password length = {}", hidden.get().chars().count()),
            ),
            example(
                palette,
                fluent_password_box(
                    title("Visible"),
                    visible,
                    PasswordBoxSettings::new().reveal_mode(PasswordRevealMode::Visible),
                    move |next| visible.set(next.to_string()),
                ),
                move || format!("Password length = {}", visible.get().chars().count()),
            ),
        ))
        .child(row(
            example(
                palette,
                fluent_password_box(
                    title("Max length 8"),
                    limited,
                    PasswordBoxSettings::new()
                        .placeholder("Up to 8 characters")
                        .max_length(8),
                    move |next| limited.set(next.to_string()),
                ),
                move || format!("Password length = {}", limited.get().chars().count()),
            ),
            example(
                palette,
                fluent_password_box(
                    title("Disabled"),
                    disabled,
                    PasswordBoxSettings::new().disabled(true),
                    move |next| disabled.set(next.to_string()),
                ),
                move || format!("Password length = {}", disabled.get().chars().count()),
            ),
        ))
}

fn action(label: &'static str, run: impl Fn() + 'static) -> impl IntoElement {
    fluent_button(label, ButtonAppearance::Default, false, run)
}

fn probe_group(heading: &'static str, field: impl IntoElement) -> impl IntoElement {
    view()
        .w(px(340.0))
        .flex_col()
        .gap(px(8.0))
        .child(field)
        .child(
            text(move || heading.to_owned())
                .text_size(px(12.0))
                .text_color(|| FluentTheme::current().palette().muted),
        )
}

fn probe_page(palette: Palette) -> View {
    let default = signal(String::new());
    let hidden = signal("Hidden seed".to_owned());
    let visible = signal("Visible seed".to_owned());
    let limited = signal(String::new());
    let limited_placeholder = signal(SharedString::from("Type up to 8"));
    let disabled = signal("Protected".to_owned());
    let rejected = signal("Keep me".to_owned());
    let reactive = signal("Reactive seed".to_owned());
    let reactive_calls = signal(0_u32);
    let mode = signal(PasswordRevealMode::Peek);
    let react_disabled = signal(false);
    let max = signal(0_u32);
    let reactive_width = signal(280.0_f32);
    let default_calls = signal(0_u32);
    let rejected_calls = signal(0_u32);

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(20.0))
        .child(row(
            example(
                palette,
                fluent_password_box(
                    title("Default"),
                    default,
                    PasswordBoxSettings::new().placeholder("Enter your password"),
                    move |next| {
                        default_calls.set(default_calls.get() + 1);
                        default.set(next.to_string());
                    },
                ),
                move || {
                    format!(
                        "default calls = {}, length = {}",
                        default_calls.get(),
                        default.get().chars().count()
                    )
                },
            ),
            example(
                palette,
                fluent_password_box(
                    title("Hidden"),
                    hidden,
                    PasswordBoxSettings::new().reveal_mode(PasswordRevealMode::Hidden),
                    move |next| hidden.set(next.to_string()),
                ),
                move || format!("hidden length = {}", hidden.get().chars().count()),
            ),
        ))
        .child(row(
            example(
                palette,
                fluent_password_box(
                    title("Visible"),
                    visible,
                    PasswordBoxSettings::new().reveal_mode(PasswordRevealMode::Visible),
                    move |next| visible.set(next.to_string()),
                ),
                move || format!("visible length = {}", visible.get().chars().count()),
            ),
                example(
                    palette,
                    fluent_password_box(
                        Prop::bind(|| None::<SharedString>),
                        limited,
                        PasswordBoxSettings::new()
                            .placeholder(limited_placeholder)
                            .max_length(8),
                    move |next| limited.set(next.to_string()),
                ),
                move || format!("limited length = {}", limited.get().chars().count()),
            ),
        ))
        .child(row(
            example(
                palette,
                fluent_password_box(
                    title("Disabled"),
                    disabled,
                    PasswordBoxSettings::new().disabled(true),
                    move |next| disabled.set(next.to_string()),
                ),
                move || format!("disabled length = {}", disabled.get().chars().count()),
            ),
            example(
                palette,
                fluent_password_box(
                    title("Rejected"),
                    rejected,
                    PasswordBoxSettings::new(),
                    move |next| {
                        rejected_calls.set(rejected_calls.get() + 1);
                        let _ = next;
                    },
                ),
                move || {
                    format!(
                        "rejected calls = {}, length = {}",
                        rejected_calls.get(),
                        rejected.get().chars().count()
                    )
                },
            ),
        ))
        .child(row(
            probe_group(
                "reactive state",
                view()
                    .w(move || px(reactive_width.get()))
                    .child(fluent_password_box(
                        title("Reactive"),
                        reactive,
                        PasswordBoxSettings::new()
                            .placeholder("Reactive")
                            .reveal_mode(mode)
                            .disabled(react_disabled)
                            .max_length(max),
                        move |next| {
                            reactive_calls.set(reactive_calls.get() + 1);
                            reactive.set(next.to_string());
                        },
                    ))
                    ,
            ),
            view()
                .w(px(300.0))
                .flex_col()
                .gap(px(8.0))
                .child(
                    text(move || {
                        format!(
                            "reactive calls = {}, length = {}, mode = {:?}, disabled = {}, max = {}, width = {:.0}",
                            reactive_calls.get(), reactive.get().chars().count(), mode.get(), react_disabled.get(), max.get(),
                            reactive_width.get()
                        )
                    })
                    .text_size(px(14.0))
                    .text_color(move || palette.ink),
                )
                .child(
                    text(move || format!("default length = {}", default.get().chars().count()))
                        .text_size(px(14.0))
                        .text_color(move || palette.ink),
                )
                .child(
                    text(move || format!("limited length = {}", limited.get().chars().count()))
                        .text_size(px(14.0))
                        .text_color(move || palette.ink),
                )
                ,
        ))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(8.0))
                .child(action("Peek mode", move || mode.set(PasswordRevealMode::Peek)))
                .child(action("Hidden mode", move || mode.set(PasswordRevealMode::Hidden)))
                .child(action("Visible mode", move || mode.set(PasswordRevealMode::Visible)))
                .child(action("Disable reactive", move || react_disabled.set(true)))
                .child(action("Enable reactive", move || react_disabled.set(false)))
                .child(action("Set reactive value", move || reactive.set("Programmatic".to_owned())))
                .child(action("Clear reactive", move || reactive.set(String::new())))
                // The probe changes the placeholder while no Header is set, so
                // the editor's accessible name must follow it at runtime.
                .child(action("Rename placeholder", move || {
                    limited_placeholder.set(SharedString::from("Enter new passcode"))
                }))
                // This probe aid lets the native smoke test write the bound
                // signal after it has re-entered the editor and armed reveal
                // (or returned focus before checking a programmatic write).
                .child(action("Deferred set reactive", move || {
                    let _task = spawn(async move {
                        timer_until(nsh_core::time::now() + std::time::Duration::from_millis(5000)).await;
                        reactive.set("Programmatic".to_owned());
                    });
                }))
                .child(action("Max 4", move || max.set(4)))
                .child(action("Unlimited", move || max.set(0)))
                .child(action("Narrow", move || reactive_width.set(64.0)))
                .child(action("Width 70", move || reactive_width.set(70.0)))
                .child(action("Width 71", move || reactive_width.set(71.0)))
                .child(action("Widen", move || reactive_width.set(280.0))),
        )
}

#[component]
fn PasswordBoxSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "PasswordBox",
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
        FluentAppRoot::of::<PasswordBoxSpecimen>(),
        FluentAppOptions {
            title: "PasswordBox".to_owned(),
            app_id: "dev.fluent.nsh.showcase.password-box".to_owned(),
            size: (1040, 1000),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
