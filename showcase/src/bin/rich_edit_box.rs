//! The RichEditBox specimen.
//!
//! A rich editor with a formatting toolbar above it, plus read-only and
//! reactive examples. Formatting is driven only through the public Fluent
//! helpers over the shared native editor session. `--probe` swaps the page
//! for a deterministic fixture the native smoke test drives with posted
//! messages, UI Automation and PrintWindow; no system input is used.

use fluent_nsh::{
    controls::{
        ButtonAppearance, RichEditBoxSettings, fluent_button, fluent_rich_edit_box,
        fluent_toggle_switch, rich_edit_is_mark_active, rich_edit_plain_text, rich_edit_session,
        rich_edit_session_with_text, rich_edit_set_selection, rich_edit_set_text,
        rich_edit_toggle_mark,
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

fn action(label: &'static str, run: impl Fn() + 'static) -> impl IntoElement {
    fluent_button(label, ButtonAppearance::Subtle, false, run)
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
            text(description)
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || palette.ink),
        )
        .child(field)
}

fn status(palette: Palette, content: impl Fn() -> String + 'static) -> impl IntoElement {
    text(content)
        .text_size(px(13.0))
        .line_height(px(18.0))
        .text_color(move || palette.muted)
}

fn mark_button(
    revision: Signal<u32>,
    editor: fluent_nsh::controls::RichEditSession,
    label: &'static str,
    mark: &'static str,
) -> impl IntoElement {
    let toggle_editor = editor.clone();
    let toggle_mark = mark.to_owned();
    action(label, move || {
        rich_edit_toggle_mark(&toggle_editor, &toggle_mark);
        revision.set(revision.get() + 1);
    })
}

fn gallery(palette: Palette) -> impl IntoElement {
    let rich = rich_edit_session_with_text(
        "Write something rich.\nSelect a word, then format it with the toolbar.",
    );
    let revision = signal(0_u32);
    let rich_changes = rich.clone();
    let rich_normal = rich_edit_session();
    let rich_readonly = rich_edit_session_with_text(
        "This document is read-only.\nYou can still select and copy its text.",
    );
    let rich_disabled = false;
    let rich_size = signal(14.0_f32);

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(24.0))
        .child(example(
            palette,
            "A rich editor with a formatting toolbar.",
            view()
                .w_full()
                .flex_col()
                .items_start()
                .gap(px(8.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(mark_button(revision, rich.clone(), "Bold", "bold"))
                        .child(mark_button(revision, rich.clone(), "Italic", "italic"))
                        .child(mark_button(
                            revision,
                            rich.clone(),
                            "Underline",
                            "underline",
                        ))
                        .child(mark_button(revision, rich.clone(), "Strike", "strike"))
                        .child(mark_button(revision, rich.clone(), "Code", "code")),
                )
                .child(
                    fluent_rich_edit_box(
                        title("Document"),
                        rich.clone(),
                        RichEditBoxSettings::new().placeholder("Start writing"),
                        move |_session| revision.set(revision.get() + 1),
                    )
                    .h(px(220.0)),
                )
                .child(status(palette, move || {
                    format!(
                        "{} characters · {} edits · bold {}, italic {}",
                        rich_edit_plain_text(&rich_changes).chars().count(),
                        revision.get(),
                        active_label(&rich_changes, "bold"),
                        active_label(&rich_changes, "italic"),
                    )
                })),
        ))
        .child(example(
            palette,
            "A RichEditBox with a header and placeholder text.",
            fluent_rich_edit_box(
                title("Enter your name:"),
                rich_normal.clone(),
                RichEditBoxSettings::new().placeholder("Name"),
                move |_| {},
            ),
        ))
        .child(example(
            palette,
            "A read-only RichEditBox with custom typography and selection highlight.",
            fluent_rich_edit_box(
                none(),
                rich_readonly.clone(),
                RichEditBoxSettings::new()
                    .readonly(true)
                    .font_family("Arial")
                    .font_size(24.0)
                    .character_spacing(200.0)
                    .foreground(AdaptiveColor::rgb(0x5178be, 0x5178be))
                    .selection_color(color(AdaptiveColor::rgb(0x008000, 0x008000)))
                    .min_width(400.0),
                move |_| {},
            )
            .h(px(112.0)),
        ))
        .child(example(
            palette,
            "A RichEditBox with spell checking and reactive sizing.",
            view()
                .w_full()
                .flex_col()
                .items_start()
                .gap(px(8.0))
                .child(
                    fluent_rich_edit_box(
                        title("Description"),
                        rich_normal,
                        RichEditBoxSettings::new()
                            .placeholder("Describe the issue")
                            .spell_check(true)
                            .selection_color(color(AdaptiveColor::rgb(0x008000, 0x008000)))
                            .font_size(rich_size)
                            .min_height(72.0)
                            .disabled(rich_disabled)
                            .min_width(400.0),
                        move |_| {},
                    )
                    .h(px(160.0)),
                )
                .child(
                    view()
                        .flex_row()
                        .gap(px(8.0))
                        .child(action("Font 24", move || rich_size.set(24.0)))
                        .child(action("Font 14", move || rich_size.set(14.0))),
                ),
        ))
}

fn active_label(editor: &fluent_nsh::controls::RichEditSession, mark: &str) -> &'static str {
    if rich_edit_is_mark_active(editor, mark) {
        "on"
    } else {
        "off"
    }
}

fn probe_page(palette: Palette) -> View {
    let input = rich_edit_session_with_text("Rich editor probe\nSecond paragraph");
    let input_calls = signal(0_u32);
    rich_edit_set_selection(&input, 1, 5);
    let placeholder = rich_edit_session();
    let read_only = rich_edit_session_with_text("Read-only document");
    rich_edit_set_selection(&read_only, 1, 10);
    let disable = signal(false);
    let sized = rich_edit_session_with_text("Sized document");
    let font_size = signal(14.0_f32);
    let mark_editor = input.clone();
    let programmatic_editor = input.clone();
    let clear_editor = input.clone();

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(16.0))
        .child(
            view()
                .w(px(560.0))
                .flex_col()
                .gap(px(8.0))
                .child(
                    fluent_rich_edit_box(
                        title("Probe input"),
                        input.clone(),
                        RichEditBoxSettings::new()
                            .placeholder("Probe placeholder")
                            .disabled(disable)
                            .font_size(font_size),
                        move |_session| input_calls.set(input_calls.get() + 1),
                    )
                    .h(px(128.0)),
                )
                .child(status(palette, move || {
                    format!(
                        "probe calls = {}; text = {:?}; bold = {}",
                        input_calls.get(),
                        rich_edit_plain_text(&input),
                        rich_edit_is_mark_active(&input, "bold"),
                    )
                })),
        )
        .child(
            view().w(px(560.0)).child(
                fluent_rich_edit_box(
                    title("Placeholder probe"),
                    placeholder,
                    RichEditBoxSettings::new().placeholder("Type here"),
                    move |_| {},
                )
                .h(px(84.0)),
            ),
        )
        .child(
            view().w(px(560.0)).child(
                fluent_rich_edit_box(
                    none(),
                    read_only,
                    RichEditBoxSettings::new()
                        .readonly(true)
                        .font_family("Arial")
                        .font_size(24.0)
                        .character_spacing(200.0)
                        .foreground(AdaptiveColor::rgb(0x5178be, 0x5178be))
                        .selection_color(color(AdaptiveColor::rgb(0x008000, 0x008000))),
                    move |_| {},
                )
                .h(px(84.0)),
            ),
        )
        .child(
            view().w(px(560.0)).child(
                fluent_rich_edit_box(
                    title("Sized probe"),
                    sized,
                    RichEditBoxSettings::new()
                        .font_size(font_size)
                        .disabled(disable)
                        .min_height(72.0),
                    move |_| {},
                )
                .h(px(96.0)),
            ),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(8.0))
                .child(action("Apply text", move || {
                    rich_edit_set_text(&programmatic_editor, "Programmatic text\nSecond line");
                }))
                .child(action("Clear text", move || {
                    rich_edit_set_text(&clear_editor, "");
                }))
                .child(action("Toggle bold", move || {
                    rich_edit_toggle_mark(&mark_editor, "bold");
                }))
                .child(action("Disable", move || disable.set(true)))
                .child(action("Enable", move || disable.set(false)))
                .child(action("Font 24", move || font_size.set(24.0)))
                .child(action("Font 14", move || font_size.set(14.0))),
        )
}

#[component]
fn RichEditBoxSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "RichEditBox",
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
        FluentAppRoot::of::<RichEditBoxSpecimen>(),
        FluentAppOptions {
            title: "RichEditBox".to_owned(),
            app_id: "dev.fluent.nsh.showcase.rich-edit-box".to_owned(),
            size: (820, 1000),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
