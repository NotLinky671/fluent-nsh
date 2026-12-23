//! The RichTextBlock specimen.
//!
//! Shows the rich document model (paragraphs, runs, nested spans, semantic bold /
//! italic / underline, hard breaks, hyperlinks and inline UI) and the reactive
//! block settings. The native probe drives the same page without touching the
//! system pointer or keyboard: it posts messages to this window, enumerates UI
//! Automation, and reads pixels with PrintWindow.

use fluent_nsh::{
    controls::{
        ButtonAppearance, CheckboxState, RichHyperlink, RichParagraph, RichRun, RichSpan, RichText,
        RichTextBlockSettings, RichTextStyle, TextTrimming, TextWrapping, fluent_button,
        fluent_checkbox, fluent_rich_text_block, fluent_toggle_switch,
    },
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

fn example(
    palette: Palette,
    description: &'static str,
    body: impl IntoElement,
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
                .text_color(palette.muted),
        )
        .child(body)
}

fn article_text(clicks: Signal<u32>) -> RichText {
    let code_style = RichTextStyle::new()
        .font_family("Consolas")
        .font_size(14.0)
        .foreground(AdaptiveColor::rgb(0x9b2d20, 0xf0a090));

    RichText::new()
        .paragraph(
            RichParagraph::new()
                .run("RichTextBlock ")
                .bold("renders formatted text")
                .run(" with ")
                .italic_text("italic")
                .run(", ")
                .underlined("underlined")
                .run(", ")
                .styled_run(RichRun::new("struck through").strikethrough())
                .run(", and ")
                .styled_run(RichRun::new("colored code").style(code_style))
                .run(" inside one paragraph."),
        )
        .paragraph(
            RichParagraph::new()
                .run("Paragraphs, ")
                .span(
                    RichSpan::new()
                        .semibold()
                        .underline()
                        .child("nested ")
                        .child(RichRun::new("spans").italic()),
                )
                .run(", explicit line breaks")
                .line_break()
                .run("start the next line without leaving the paragraph. ")
                .child(RichRun::new("A hard break also survives NoWrap.")),
        )
        .paragraph(
            RichParagraph::new()
                .run("Visit the ")
                .hyperlink(
                    RichHyperlink::new(
                        "https://learn.microsoft.com/windows/apps/design/controls/rich-text-block",
                    )
                    .run("RichTextBlock documentation"),
                )
                .run(" or use an action link: ")
                .hyperlink(
                    RichHyperlink::action(move || clicks.update(|count| *count += 1))
                        .run("Activate the counting link"),
                )
                .run("."),
        )
        .paragraph(
            RichParagraph::new()
                .run("Inline UI keeps a small ")
                .inline_ui(
                    text("badge")
                        .text_size(px(12.0))
                        .text_color(AdaptiveColor::rgb(0xffffff, 0xffffff))
                        .bg(AdaptiveColor::rgb(0x0f6cbd, 0x60cdff))
                        .rounded(px(4.0))
                        .px(px(6.0))
                        .py(px(1.0)),
                )
                .run(" alongside its surrounding text."),
        )
}

#[component]
fn RichTextBlockSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "RichTextBlock",
        FluentWindowOptions::default(),
        theme,
        move || {
            let theme = FluentTheme::current();
            let palette = theme.palette();
            let expansive = signal(false);
            let accent = signal(false);
            let limited = signal(false);
            let clicks = signal(0_u32);
            let size = computed(move || if expansive.get() { 24.0 } else { 16.0 });
            let foreground = computed(move || {
                if accent.get() {
                    palette.action
                } else {
                    palette.ink
                }
            });
            let max_lines = computed(move || if limited.get() { 3 } else { 0 });
            let dark = computed(move || appearance.get() == Appearance::Dark);

            let reactive = fluent_rich_text_block(
                article_text(clicks),
                RichTextBlockSettings::new()
                    .font_size(size)
                    .foreground(foreground)
                    .wrapping(TextWrapping::Wrap)
                    .trimming(TextTrimming::WordEllipsis)
                    .max_lines(max_lines)
                    .line_height(computed(move || if expansive.get() { 34.0 } else { 24.0 })),
            );

            specimen(
                view()
                    .w_full()
                    .flex_col()
                    .items_start()
                    .gap(px(20.0))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                text("RichTextBlock")
                                    .text_size(px(28.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(
                                view()
                                    .flex_grow(1.0)
                                    .child(""),
                            )
                            .child(fluent_toggle_switch(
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
                            )),
                    )
                    .child(
                        text("Read-only rich text: Paragraph, Span, Run, LineBreak, Hyperlink and InlineUIContainer.")
                            .text_size(px(14.0))
                            .text_color(palette.muted),
                    )
                    .child(example(
                        palette,
                        "Gallery: nested runs and spans, a hard break, hyperlinks and inline UI.",
                        view().w(px(720.0)).child(fluent_rich_text_block(
                            article_text(clicks),
                            RichTextBlockSettings::new()
                                .font_size(16.0)
                                .line_height(24.0)
                                .wrapping(TextWrapping::Wrap)
                        )),
                    ))
                    .child(example(
                        palette,
                        "Reactive: size, foreground, line height and MaxLines update through signals.",
                        view().w(px(720.0)).child(reactive),
                    ))
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(12.0))
                            .child(fluent_checkbox(
                                "Large type",
                                computed(move || {
                                    if expansive.get() {
                                        CheckboxState::Checked
                                    } else {
                                        CheckboxState::Unchecked
                                    }
                                }),
                                false,
                                move |state| expansive.set(state == CheckboxState::Checked),
                            ))
                            .child(fluent_checkbox(
                                "Accent text",
                                computed(move || {
                                    if accent.get() {
                                        CheckboxState::Checked
                                    } else {
                                        CheckboxState::Unchecked
                                    }
                                }),
                                false,
                                move |state| accent.set(state == CheckboxState::Checked),
                            ))
                            .child(fluent_checkbox(
                                "Limit to 3 lines",
                                computed(move || {
                                    if limited.get() {
                                        CheckboxState::Checked
                                    } else {
                                        CheckboxState::Unchecked
                                    }
                                }),
                                false,
                                move |state| limited.set(state == CheckboxState::Checked),
                            ))
                            .child(fluent_button(
                                "Count link",
                                ButtonAppearance::Default,
                                false,
                                move || clicks.update(|count| *count += 1),
                            )),
                    )
                    .child(
                        text(move || {
                            format!(
                                "state: size={}, accent={}, limited={}, link activations={}",
                                if expansive.get() { 24 } else { 16 },
                                accent.get(),
                                limited.get(),
                                clicks.get(),
                            )
                        })
                        .text_size(px(14.0))
                        .text_color(palette.ink)
                        .on_press(move || clicks.update(|count| *count += 1)),
                    )
                    .child(
                        view()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                text("Font size, weight, style and text decorations:")
                                    .text_size(px(12.0))
                                    .text_color(palette.muted),
                            )
                            .child(
                                text("Underline · strikethrough · 24 DIP semibold · italic · custom foreground")
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::BOLD)
                                    .italic()
                                    .underline()
                                    .line_through()
                                    .text_color(AdaptiveColor::rgb(0x0f6cbd, 0x7cc4ff)),
                            ),
                    ),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<RichTextBlockSpecimen>(),
        FluentAppOptions {
            title: "RichTextBlock".to_owned(),
            app_id: "dev.fluent.nsh.showcase.rich-text-block".to_owned(),
            size: (900, 820),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
