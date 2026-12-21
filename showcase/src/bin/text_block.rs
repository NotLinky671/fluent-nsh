//! The TextBlock specimen: the WinUI text styles, and the wrapping, trimming,
//! alignment and spacing options of a text block.
//!
//! `TextBlock` has no interaction states or animation, so the readouts here are
//! the text itself: the probe reads the UI Automation tree (name and bounds) and
//! the painted pixels to verify size, wrapping, trimming and colour.

use fluent_nsh::{
    controls::{
        FontStyle, TextAlignment, TextBlockSettings, TextBlockStyle, TextTrimming, TextWrapping,
        fluent_text_block,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

const WEIGHT_SAMPLE: &str = "The quick brown fox jumps over the lazy dog";
const SPACING_SAMPLE: &str = "Spaced text";
const LINE_HEIGHT_SAMPLE: &str =
    "A wrapped sentence inside a narrow column that occupies two lines.";
const LONG_ONE: &str = "The quick brown fox jumps over the lazy dog and then keeps on running past the edge of the window";
const LONG_TWO: &str = "A much longer paragraph that is meant to occupy at least three lines inside a narrow three hundred DIP column so its second line can be seen to end cleanly when the maximum line count is two";
const EXPLICIT_LINES: &str = "First explicit line\nSecond explicit line\nThird explicit line";
const STYLE_RESET_SAMPLE: &str = "Style reset upright: llllllllllllllllllllllllll";
const GROUP_SELECTABLE: &str = "Group selection · enabled block";
const GROUP_EXCLUDED: &str = "Group selection · disabled block";

const ROLES: [(TextBlockStyle, &str, &str); 10] = [
    (
        TextBlockStyle::Default,
        "Default",
        "TextBlock default · 14 DIP Regular",
    ),
    (
        TextBlockStyle::Caption,
        "Caption",
        "Caption · 12 DIP Regular",
    ),
    (TextBlockStyle::Body, "Body", "Body · 14 DIP Regular"),
    (
        TextBlockStyle::BodyStrong,
        "Body Strong",
        "Body Strong · 14 DIP Semibold",
    ),
    (
        TextBlockStyle::BodyLarge,
        "Body Large",
        "Body Large · 18 DIP Regular",
    ),
    (
        TextBlockStyle::BodyLargeStrong,
        "Body Large Strong",
        "Body Large Strong · 18 DIP Semibold",
    ),
    (
        TextBlockStyle::Subtitle,
        "Subtitle",
        "Subtitle · 20 DIP Semibold",
    ),
    (TextBlockStyle::Title, "Title", "Title · 28 DIP Semibold"),
    (
        TextBlockStyle::TitleLarge,
        "Title Large",
        "Title Large · 40 DIP Semibold",
    ),
    (
        TextBlockStyle::Display,
        "Display",
        "Display · 68 DIP Semibold",
    ),
];

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(palette.muted)
}

fn section(palette: Palette, title: &'static str, cases: impl IntoElement) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(10.0))
        .child(
            text(title)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.muted),
        )
        .child(cases)
}

fn specimen_case(
    palette: Palette,
    label: &'static str,
    content: impl Into<Prop<SharedString>>,
    settings: TextBlockSettings,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(2.0))
        .child(caption(palette, label))
        .child(fluent_text_block(content, settings))
}

fn wrapping_cases(palette: Palette) -> impl IntoElement {
    let column = || view().w(px(340.0)).flex_col().gap(px(14.0)).items_start();

    column()
        .child(specimen_case(
            palette,
            "NoWrap + CharacterEllipsis",
            format!("NoWrap ellipsis: {LONG_ONE}"),
            TextBlockSettings::new()
                .wrapping(TextWrapping::NoWrap)
                .trimming(TextTrimming::CharacterEllipsis),
        ))
        .child(specimen_case(
            palette,
            "NoWrap, TextTrimming::None",
            format!("NoWrap clip: {LONG_ONE}"),
            TextBlockSettings::new()
                .wrapping(TextWrapping::NoWrap)
                .trimming(TextTrimming::None),
        ))
        .child(specimen_case(
            palette,
            "Wrap, max 2 lines, CharacterEllipsis",
            format!("Wrap max-2 ellipsis: {LONG_TWO}"),
            TextBlockSettings::new()
                .wrapping(TextWrapping::Wrap)
                .max_lines(2_u32)
                .trimming(TextTrimming::CharacterEllipsis),
        ))
        .child(specimen_case(
            palette,
            "Wrap, max 2 lines, no trimming",
            format!("Wrap max-2 clip: {LONG_TWO}"),
            TextBlockSettings::new()
                .wrapping(TextWrapping::Wrap)
                .max_lines(2_u32)
                .trimming(TextTrimming::None),
        ))
        .child(specimen_case(
            palette,
            "WrapWholeWords, max 1 line, WordEllipsis",
            format!("WrapWholeWords max-1 ellipsis: {LONG_ONE}"),
            TextBlockSettings::new()
                .wrapping(TextWrapping::WrapWholeWords)
                .max_lines(1_u32)
                .trimming(TextTrimming::WordEllipsis),
        ))
        // Explicit newlines are lines of their own: NoWrap must keep them and
        // MaxLines must count them. MaxLines 0 shows all three, 2 cuts after
        // the second line and 1 cuts after the first.
        .child(specimen_case(
            palette,
            "NoWrap, three explicit lines, no limit",
            EXPLICIT_LINES,
            TextBlockSettings::new()
                .wrapping(TextWrapping::NoWrap)
                .trimming(TextTrimming::None),
        ))
        .child(specimen_case(
            palette,
            "NoWrap, explicit lines, max 2 lines, CharacterEllipsis",
            EXPLICIT_LINES,
            TextBlockSettings::new()
                .wrapping(TextWrapping::NoWrap)
                .max_lines(2_u32)
                .trimming(TextTrimming::CharacterEllipsis),
        ))
        .child(specimen_case(
            palette,
            "NoWrap, explicit lines, max 1 line, CharacterEllipsis",
            EXPLICIT_LINES,
            TextBlockSettings::new()
                .wrapping(TextWrapping::NoWrap)
                .max_lines(1_u32)
                .trimming(TextTrimming::CharacterEllipsis),
        ))
        .child(specimen_case(
            palette,
            "Named style default: wraps, character ellipsis",
            format!("Body style wraps: {LONG_TWO}"),
            TextBlockSettings::new().style(TextBlockStyle::Body),
        ))
        .child(specimen_case(
            palette,
            "Wrap, no limit",
            format!("Wrap unlimited: {LONG_TWO}"),
            TextBlockSettings::new()
                .wrapping(TextWrapping::Wrap)
                .trimming(TextTrimming::None),
        ))
        // Two equal paragraphs that each wrap onto two lines: only the
        // explicit line height differs, so the UIA heights expose it.
        .child(specimen_case(
            palette,
            "Natural line height, 14 DIP",
            LINE_HEIGHT_SAMPLE,
            TextBlockSettings::new()
                .wrapping(TextWrapping::Wrap)
                .trimming(TextTrimming::None),
        ))
        .child(specimen_case(
            palette,
            "LineHeight 32 DIP, 14 DIP",
            LINE_HEIGHT_SAMPLE,
            TextBlockSettings::new()
                .wrapping(TextWrapping::Wrap)
                .trimming(TextTrimming::None)
                .line_height(32.0),
        ))
}

fn alignment_cases() -> impl IntoElement {
    let row = |align: TextAlignment, value: &'static str| {
        fluent_text_block(
            value,
            TextBlockSettings::new()
                .wrapping(TextWrapping::Wrap)
                .trimming(TextTrimming::None)
                .alignment(align),
        )
    };
    view()
        .w(px(360.0))
        .flex_col()
        .gap(px(8.0))
        .child(row(
            TextAlignment::Left,
            "Left aligned text inside a fixed-width column that wraps onto another line",
        ))
        .child(row(
            TextAlignment::Center,
            "Centered text inside a fixed-width column that wraps onto another line",
        ))
        .child(row(
            TextAlignment::Right,
            "Right aligned text inside a fixed-width column that wraps onto another line",
        ))
        .child(row(
            TextAlignment::Justify,
            "Justified text inside a fixed-width column that wraps onto another line",
        ))
}

#[component]
fn TextBlockSpecimen() -> impl IntoElement {
    let (theme, _appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "TextBlock",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let expanded = signal(false);

            let role_rows = ROLES.into_iter().fold(
                view().flex_col().gap(px(12.0)).items_start(),
                |rows, (style, label, sample)| {
                    rows.child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(16.0))
                            .child(
                                view()
                                    .w(px(150.0))
                                    .flex_shrink_0()
                                    .child(caption(palette, label)),
                            )
                            .child(fluent_text_block(
                                sample,
                                TextBlockSettings::new().style(style),
                            )),
                    )
                },
            );

            let reactive_content = computed(move || {
                if expanded.get() {
                    SharedString::from("Reactive text · expanded state")
                } else {
                    SharedString::from("Reactive text · standard state")
                }
            });
            let reactive_size = computed(move || if expanded.get() { 28.0_f32 } else { 14.0_f32 });
            let reactive_color = computed(move || {
                if expanded.get() {
                    palette.accent_fill
                } else {
                    palette.ink
                }
            });

            specimen(
                view()
                    .flex_col()
                    .items_start()
                    .gap(px(28.0))
                    .child(section(palette, "WinUI typography roles", role_rows))
                    .child(section(
                        palette,
                        "Wrapping and trimming (340 DIP column)",
                        wrapping_cases(palette),
                    ))
                    .child(section(
                        palette,
                        "Formatting",
                        view()
                            .flex_col()
                            .gap(px(10.0))
                            .items_start()
                            // Three weights share one string so the probe can compare
                            // the ink coverage of the three painted nodes directly.
                            .child(specimen_case(
                                palette,
                                "FontWeight::NORMAL (400), 14 DIP",
                                WEIGHT_SAMPLE,
                                TextBlockSettings::new().font_weight(FontWeight::NORMAL),
                            ))
                            .child(specimen_case(
                                palette,
                                "FontWeight::SEMIBOLD (600), 14 DIP",
                                WEIGHT_SAMPLE,
                                TextBlockSettings::new().font_weight(FontWeight::SEMIBOLD),
                            ))
                            .child(specimen_case(
                                palette,
                                "FontWeight::BOLD (700), 14 DIP",
                                WEIGHT_SAMPLE,
                                TextBlockSettings::new().font_weight(FontWeight::BOLD),
                            ))
                            .child(specimen_case(
                                palette,
                                "Italic + semibold, 14 DIP",
                                "Italic semibold text",
                                TextBlockSettings::new()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_style(FontStyle::Italic),
                            ))
                            // Both children inherit italic from the same
                            // parent: the first one's Normal style must reset
                            // it, the second one's Italic style keeps it.
                            .child(
                                view()
                                    .flex_col()
                                    .items_start()
                                    .gap(px(4.0))
                                    .child(caption(
                                        palette,
                                        "Normal (first) and Italic (second) inside an italic parent",
                                    ))
                                    .child(
                                        view()
                                            .italic()
                                            .flex_col()
                                            .items_start()
                                            .gap(px(4.0))
                                            .child(fluent_text_block(
                                                STYLE_RESET_SAMPLE,
                                                TextBlockSettings::new().font_size(24.0),
                                            ))
                                            .child(fluent_text_block(
                                                STYLE_RESET_SAMPLE,
                                                TextBlockSettings::new()
                                                    .font_size(24.0)
                                                    .font_style(FontStyle::Italic),
                                            )),
                                    ),
                            )
                            // Same string with and without tracking: the UIA width
                            // difference is the painted character spacing.
                            .child(specimen_case(
                                palette,
                                "CharacterSpacing 0, 24 DIP",
                                SPACING_SAMPLE,
                                TextBlockSettings::new().font_size(24.0),
                            ))
                            .child(specimen_case(
                                palette,
                                "CharacterSpacing 200 (0.2 em), 24 DIP",
                                SPACING_SAMPLE,
                                TextBlockSettings::new()
                                    .font_size(24.0)
                                    .character_spacing(200.0),
                            ))
                            .child(specimen_case(
                                palette,
                                "FontFamily Consolas, 16 DIP",
                                "Consolas monospace 16",
                                TextBlockSettings::new()
                                    .font_family(SharedString::from("Consolas"))
                                    .font_size(16.0),
                            ))
                            .child(fluent_text_block(
                                "Accent text",
                                TextBlockSettings::new().foreground(palette.accent_fill),
                            ))
                            .child(
                                view()
                                    .bg(palette.surface)
                                    .border_1()
                                    .border_color(palette.border)
                                    .child(fluent_text_block(
                                        "Padded text",
                                        TextBlockSettings::new()
                                            .font_size(18.0)
                                            .padding(Edges::from([8.0_f32, 16.0, 12.0, 24.0])),
                                    )),
                            )
                            .child(fluent_text_block(
                                "Selectable text: drag across this sentence to copy it",
                                TextBlockSettings::new()
                                    .selectable(true)
                                    .selection_color(hsla(0.08, 1.0, 0.55, 1.0)),
                            ))
                            // A selectable view lets its texts be selected
                            // together. The enabled block opts in; the disabled
                            // block keeps selectable(false) and stays out.
                            .child(
                                view()
                                    .selectable(true)
                                    .selection_color(hsla(0.08, 1.0, 0.55, 1.0))
                                    .flex_col()
                                    .items_start()
                                    .gap(px(6.0))
                                    .child(fluent_text_block(
                                        GROUP_SELECTABLE,
                                        TextBlockSettings::new().selectable(true),
                                    ))
                                    .child(fluent_text_block(
                                        GROUP_EXCLUDED,
                                        TextBlockSettings::new().selectable(false),
                                    )),
                            ),
                    ))
                    .child(section(palette, "Alignment", alignment_cases()))
                    .child(section(
                        palette,
                        "Reactive properties",
                        view()
                            .flex_col()
                            .gap(px(10.0))
                            .items_start()
                            .child(
                                view().flex_row().items_center().gap(px(12.0)).child(
                                    fluent_text_block(
                                        reactive_content,
                                        TextBlockSettings::new()
                                            .font_size(reactive_size)
                                            .foreground(reactive_color),
                                    ),
                                ),
                            )
                            .child(fluent_nsh::controls::fluent_checkbox(
                                "Expand text",
                                computed(move || {
                                    if expanded.get() {
                                        fluent_nsh::controls::CheckboxState::Checked
                                    } else {
                                        fluent_nsh::controls::CheckboxState::Unchecked
                                    }
                                }),
                                false,
                                move |state| {
                                    expanded
                                        .set(state == fluent_nsh::controls::CheckboxState::Checked)
                                },
                            )),
                    )),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<TextBlockSpecimen>(),
        FluentAppOptions {
            title: "TextBlock".to_owned(),
            app_id: "dev.fluent.nsh.showcase.text-block".to_owned(),
            size: (1040, 860),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
