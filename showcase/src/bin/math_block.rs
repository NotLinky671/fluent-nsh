//! The math specimen.
//!
//! Typeset formulas from LaTeX sources three ways: the standalone
//! `MathBlock`, formulas mixed into `RichTextBlock` text, and formula nodes
//! inside `RichEditBox`. `--probe` swaps the page for a deterministic fixture
//! the native smoke test drives with posted window messages, UI Automation and
//! PrintWindow; no system input is used.
//!
//! WinUI 3 has no public math control or math text API: Microsoft's math
//! renderer is internal to `RichEditBox`. These controls are this library's
//! own extension over the same LaTeX input.

use fluent_nsh::{
    controls::{
        ButtonAppearance, MathAlignment, MathBlockSettings, RichEditBoxSettings, RichEditSession,
        RichHyperlink, RichParagraph, RichRun, RichText, RichTextBlockSettings, RichTextStyle,
        SliderSettings, TextBoxSettings, TextWrapping, fluent_button, fluent_math_block,
        fluent_rich_edit_box, fluent_rich_text_block, fluent_slider, fluent_text_box,
        fluent_toggle_switch, rich_edit_delete_selection, rich_edit_insert_math,
        rich_edit_insert_math_block, rich_edit_is_math_selected, rich_edit_plain_text,
        rich_edit_redo, rich_edit_replace_math, rich_edit_restore_document_text,
        rich_edit_save_document_text, rich_edit_session_with_text, rich_edit_set_selection,
        rich_edit_set_text, rich_edit_undo,
    },
    math::{MathDisplayMode, MathExpression, is_math_node, math_size},
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

/// The formulas the component promises: powers, a fraction, a radical, Greek
/// letters and relations.
const BASICS: [(&str, &str); 5] = [
    (r"E = mc^2", "Mass and energy"),
    (r"x^2 + y^2 = z^2", "Pythagoras"),
    (
        r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
        "The quadratic formula",
    ),
    (r"\alpha + \beta = \gamma", "Greek letters"),
    (r"\forall x \in \mathbb{R}: x^2 \ge 0", "Relations and sets"),
];

/// The structures that need real typesetting: nesting, radicals with an
/// index, limits above and below, and a matrix.
const COMPLEX: [(&str, &str); 6] = [
    (r"\frac{1}{1 + \frac{1}{x}}", "Nested fraction"),
    (r"\sqrt{x^2 + y^2} + \sqrt[3]{x}", "Radical and cube root"),
    (r"\sum_{i=1}^{n} i = \frac{n(n+1)}{2}", "Sum with limits"),
    (r"\int_{0}^{1} x^2 \, dx = \frac{1}{3}", "Integral"),
    (r"\lim_{x \to 0} \frac{\sin x}{x} = 1", "Limit"),
    (r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}", "Matrix"),
];

fn title(label: &'static str) -> Prop<Option<SharedString>> {
    Prop::bind(move || Some(SharedString::from(label)))
}

fn action(label: &'static str, run: impl Fn() + 'static) -> impl IntoElement {
    fluent_button(label, ButtonAppearance::Subtle, false, run)
}

fn caption(palette: Palette, label: impl Into<SharedString>) -> impl IntoElement {
    text(label.into())
        .text_size(px(13.0))
        .line_height(px(18.0))
        .text_color(move || palette.muted)
}

fn section(
    palette: Palette,
    heading: &'static str,
    description: &'static str,
    body: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(10.0))
        .child(
            text(heading)
                .text_size(px(20.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || palette.ink),
        )
        .child(
            text(description)
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || palette.muted),
        )
        .child(body)
}

/// One block formula per row, centred, with its source named below it.
fn formula_rows(palette: Palette, cases: &[(&str, &str)], size: f32) -> impl IntoElement {
    let mut rows = view().w_full().flex_col().items_start().gap(px(10.0));
    for (source, label) in cases {
        let expression =
            MathExpression::new(source.to_string()).display_mode(MathDisplayMode::Block);
        rows = rows.child(
            view()
                .w_full()
                .flex_col()
                .items_start()
                .gap(px(2.0))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .justify_center()
                        .py(px(6.0))
                        .child(fluent_math_block(
                            expression,
                            MathBlockSettings::new()
                                .font_size(size)
                                .alignment(MathAlignment::Center),
                        )),
                )
                .child(caption(palette, label.to_string())),
        );
    }
    rows
}

/// Chinese, English and numbers flowing around inline formulas.
fn mixed_text() -> RichText {
    RichText::new()
        .paragraph(
            RichParagraph::new()
                .run("根据质能方程 ")
                .math(r"E = mc^2")
                .run("，质量与能量是等价的。"),
        )
        .paragraph(
            RichParagraph::new()
                .run("匀加速运动的位移是 ")
                .math(r"s = v_0 t + \frac{1}{2} a t^2")
                .run("，其中初速度 ")
                .math("v_0")
                .run(" 与加速度 ")
                .math("a")
                .run(" 决定这条曲线。"),
        )
        .paragraph(
            RichParagraph::new()
                .run("An English sentence wraps around an inline formula like ")
                .math(r"\sqrt{x^2 + y^2}")
                .run(" without breaking its line box, while a nested fraction ")
                .math(r"\frac{1}{1 + \frac{1}{x}}")
                .run(" makes the line taller."),
        )
}

/// A read-only document with plain, bold, italic, linked and formula spans.
fn formatted_text() -> RichText {
    let source_style = RichTextStyle::new().font_family("Consolas").font_size(15.0);
    RichText::new()
        .paragraph(
            RichParagraph::new()
                .run("A read-only document mixes ")
                .bold("semantic bold")
                .run(", ")
                .italic_text("italic")
                .run(", an inline formula ")
                .math(r"E = mc^2")
                .run(", and a ")
                .hyperlink(
                    RichHyperlink::new(
                        "https://learn.microsoft.com/windows/apps/design/controls/rich-edit-box",
                    )
                    .run("documentation link"),
                )
                .run("."),
        )
        .paragraph(
            RichParagraph::new()
                .run("Its plain-text projection keeps the source: ")
                .styled_run(RichRun::new(r"\frac{a}{b} is TeX, not a picture").style(source_style))
                .run("."),
        )
}

fn inline_section(palette: Palette) -> impl IntoElement {
    section(
        palette,
        "Inline formulas in rich text",
        "A formula is an attachment in the paragraph's line box: the line grows \
         to hold a fraction or a radical, and the text wraps around it.",
        view().w(px(760.0)).child(fluent_rich_text_block(
            mixed_text(),
            RichTextBlockSettings::new()
                .font_size(16.0)
                .line_height(26.0)
                .wrapping(TextWrapping::Wrap),
        )),
    )
}

fn live_preview(palette: Palette) -> impl IntoElement {
    let source = signal(String::from(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"));
    let size = signal(20.0_f64);
    let block = signal(true);
    let accent = signal(false);
    let expression = Prop::bind(move || {
        MathExpression::new(source.get()).display_mode(if block.get() {
            MathDisplayMode::Block
        } else {
            MathDisplayMode::Inline
        })
    });
    let foreground = Prop::bind(move || {
        if accent.get() {
            palette.action
        } else {
            palette.ink
        }
    });
    let measured = move || match math_size(&expression.get(), size.get() as f32) {
        Ok((width, height)) => format!(
            "{width:.1} by {height:.1} DIP at {:.0} DIP per em",
            size.get()
        ),
        Err(error) => format!("cannot typeset: {error}"),
    };

    section(
        palette,
        "Live preview",
        "Edit the source: every keystroke re-parses, re-lays out and repaints. A source \
         that does not parse keeps its text and reports why.",
        view()
            .w(px(760.0))
            .flex_col()
            .items_start()
            .gap(px(12.0))
            .child(fluent_text_box(
                title("Formula source (LaTeX)"),
                source,
                TextBoxSettings::new().placeholder(r"\frac{a}{b}"),
                move |next| source.set(next.to_string()),
            ))
            .child(view().w(px(420.0)).child(fluent_slider(
                title("Font size"),
                size,
                SliderSettings::new().range(12.0, 48.0).step(1.0),
                move |next| size.set(next),
            )))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(16.0))
                    .child(fluent_toggle_switch(
                        title("Display formula"),
                        block,
                        false,
                        move |checked| block.set(checked),
                    ))
                    .child(fluent_toggle_switch(
                        title("Accent colour"),
                        accent,
                        false,
                        move |checked| accent.set(checked),
                    )),
            )
            .child(
                view()
                    .w_full()
                    .p(px(12.0))
                    .rounded(px(4.0))
                    .bg(move || palette.surface)
                    .child(fluent_math_block(
                        expression,
                        MathBlockSettings::new()
                            .font_size(Prop::bind(move || size.get() as f32))
                            .foreground(foreground)
                            .alignment(MathAlignment::Center),
                    )),
            )
            .child(
                text(measured)
                    .text_size(px(13.0))
                    .text_color(move || palette.muted),
            ),
    )
}

fn rich_text_section(palette: Palette) -> impl IntoElement {
    let text_model = formatted_text();
    let plain = text_model.plain_text();
    section(
        palette,
        "Formulas in a formatted document",
        "Bold, italic, links and formulas share one paragraph. The plain text below is \
         what copying it produces: every formula keeps its TeX source.",
        view()
            .w(px(760.0))
            .flex_col()
            .items_start()
            .gap(px(10.0))
            .child(fluent_rich_text_block(
                text_model,
                RichTextBlockSettings::new()
                    .font_size(16.0)
                    .line_height(26.0)
                    .wrapping(TextWrapping::Wrap),
            ))
            .child(
                text(plain)
                    .text_size(px(13.0))
                    .line_height(px(19.0))
                    .text_color(move || palette.muted),
            ),
    )
}

fn editor_section(palette: Palette) -> impl IntoElement {
    let editor = rich_edit_session_with_text(
        "Select a word, then insert a formula at the caret.\nA formula is one document node: select it whole, delete it, replace it, undo it.",
    );
    let revision = signal(0_u32);
    let saved = signal(None::<String>);
    let status_editor = editor.clone();
    let (insert_editor, block_editor) = (editor.clone(), editor.clone());
    let (replace_editor, delete_editor) = (editor.clone(), editor.clone());
    let (undo_editor, redo_editor) = (editor.clone(), editor.clone());
    let (save_editor, restore_editor) = (editor.clone(), editor.clone());

    section(
        palette,
        "Formulas in the rich editor",
        "Formulas are document nodes in the editor's own schema, so they undo, save \
         and restore with the text around them.",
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
                    .child(action("Insert inline", move || {
                        rich_edit_insert_math(&insert_editor, &MathExpression::new("x^2"));
                        revision.set(revision.get() + 1);
                    }))
                    .child(action("Insert block", move || {
                        rich_edit_insert_math_block(
                            &block_editor,
                            &MathExpression::new(r"\frac{a}{b}"),
                        );
                        revision.set(revision.get() + 1);
                    }))
                    .child(action("Replace formula", move || {
                        if rich_edit_is_math_selected(&replace_editor) {
                            rich_edit_replace_math(
                                &replace_editor,
                                &MathExpression::new(r"\frac{\pi r^2}{2}"),
                            );
                        }
                        revision.set(revision.get() + 1);
                    }))
                    .child(action("Delete selection", move || {
                        rich_edit_delete_selection(&delete_editor);
                        revision.set(revision.get() + 1);
                    }))
                    .child(action("Undo", move || {
                        rich_edit_undo(&undo_editor);
                        revision.set(revision.get() + 1);
                    }))
                    .child(action("Redo", move || {
                        rich_edit_redo(&redo_editor);
                        revision.set(revision.get() + 1);
                    }))
                    .child(action("Save", move || {
                        saved.set(Some(rich_edit_save_document_text(&save_editor)));
                    }))
                    .child(action("Restore", move || {
                        if let Some(document) = saved.get() {
                            rich_edit_restore_document_text(&restore_editor, &document);
                            revision.set(revision.get() + 1);
                        }
                    })),
            )
            .child(
                fluent_rich_edit_box(
                    title("Document with formulas"),
                    editor.clone(),
                    RichEditBoxSettings::new().placeholder("Insert a formula"),
                    move |_session| revision.set(revision.get() + 1),
                )
                .h(px(200.0)),
            )
            .child(caption(
                palette,
                "Plain text keeps each formula as $...$ or $$...$$, never as a picture.",
            ))
            .child(
                text(move || {
                    format!(
                        "{} characters · {} edits · formula selected: {}",
                        rich_edit_plain_text(&status_editor).chars().count(),
                        revision.get(),
                        if rich_edit_is_math_selected(&status_editor) {
                            "yes"
                        } else {
                            "no"
                        },
                    )
                })
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(move || palette.muted),
            ),
    )
}

fn gallery(palette: Palette) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(40.0))
        .child(section(
            palette,
            "Basics",
            "Powers, a fraction, a radical and symbols, each centred on its own line.",
            formula_rows(palette, &BASICS, 22.0),
        ))
        .child(section(
            palette,
            "Complex layouts",
            "Nested fractions, indexed roots, limits, integrals, sums and a matrix keep \
             their rules, joins and script sizes.",
            formula_rows(palette, &COMPLEX, 22.0),
        ))
        .child(inline_section(palette))
        .child(live_preview(palette))
        .child(rich_text_section(palette))
        .child(editor_section(palette))
}

/// The formula the probe measures, at the probe's own size.
const PROBE_SOURCE: &str = r"\frac{1}{1 + \frac{1}{x}}";
/// A formula that does not parse: the fallback must report, not crash.
const PROBE_BROKEN: &str = r"\frac{a}";

/// What the probe has measured so far: the box of a good formula and the
/// error of a broken one, both recomputed as the size changes.
fn measured_probe(palette: Palette, size: Signal<f32>) -> impl IntoElement {
    text(move || {
        let good = math_size(
            &MathExpression::new(PROBE_SOURCE).display_mode(MathDisplayMode::Block),
            size.get(),
        );
        let broken = math_size(&MathExpression::new(PROBE_BROKEN), size.get());
        format!(
            "probe box = {:?}; probe error = {:?}",
            good.map(|(width, height)| (width.round(), height.round())),
            broken.err().map(|error| error.message()),
        )
    })
    .text_size(px(13.0))
    .line_height(px(18.0))
    .text_color(move || palette.muted)
}

/// Selects the first formula in `session`: a formula is edited whole, so the
/// probe needs a selection over it before it can replace or delete one.
fn select_first_formula(session: &RichEditSession) -> bool {
    let state = session.state();
    let doc = state.doc();
    let mut found = None;
    doc.nodes_between(0, doc.content().size(), &mut |node, offset, _, _| {
        if found.is_none() && is_math_node(node) {
            found = Some((offset, node.node_size()));
            return false;
        }
        true
    });
    let Some((at, size)) = found else {
        return false;
    };
    rich_edit_set_selection(session, at as u32, (at + size) as u32);
    true
}

fn probe_page(palette: Palette) -> View {
    let block_size = signal(24.0_f32);
    let session = rich_edit_session_with_text("");
    let calls = signal(0_u32);
    let saved = signal(None::<String>);
    let status_editor = session.clone();
    let (inline_editor, block_editor) = (session.clone(), session.clone());
    let (replace_editor, delete_editor) = (session.clone(), session.clone());
    let (undo_editor, redo_editor) = (session.clone(), session.clone());
    let (select_editor, block_replace_editor) = (session.clone(), session.clone());
    let (save_editor, clear_editor, restore_editor) =
        (session.clone(), session.clone(), session.clone());

    view()
        .w(px(820.0))
        .flex_col()
        .items_start()
        .gap(px(10.0))
        .child(caption(palette, "Probe block"))
        .child(
            view().w_full().child(fluent_math_block(
                MathExpression::new(r"\frac{1}{1 + \frac{1}{x}}")
                    .display_mode(MathDisplayMode::Block),
                MathBlockSettings::new()
                    .font_size(block_size)
                    .alignment(MathAlignment::Center),
            )),
        )
        .child(caption(palette, "Probe inline"))
        .child(fluent_rich_text_block(
            RichText::new().paragraph(
                RichParagraph::new()
                    .run("The tangent of an angle is ")
                    .math(r"\tan \theta = \frac{\sin \theta}{\cos \theta}")
                    .run(" in this line."),
            ),
            RichTextBlockSettings::new()
                .font_size(16.0)
                .line_height(24.0)
                .wrapping(TextWrapping::Wrap),
        ))
        .child(caption(palette, "Probe error"))
        .child(fluent_math_block(
            MathExpression::new(r"\frac{a}"),
            MathBlockSettings::new().font_size(20.0),
        ))
        .child(measured_probe(palette, block_size))
        .child(caption(palette, "Probe editor"))
        .child(
            view().w_full().child(
                fluent_rich_edit_box(
                    title("Probe document"),
                    session.clone(),
                    RichEditBoxSettings::new().placeholder("Insert a formula"),
                    move |_session| calls.set(calls.get() + 1),
                )
                .h(px(140.0)),
            ),
        )
        .child(
            text(move || {
                format!(
                    "probe text = {:?}; selected = {}; calls = {}",
                    rich_edit_plain_text(&status_editor),
                    rich_edit_is_math_selected(&status_editor),
                    calls.get(),
                )
            })
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(move || palette.muted),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(8.0))
                .child(action("Probe insert inline", move || {
                    rich_edit_insert_math(&inline_editor, &MathExpression::new("x^2"));
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe insert block", move || {
                    rich_edit_insert_math_block(
                        &block_editor,
                        &MathExpression::new(r"\frac{a}{b}"),
                    );
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe replace", move || {
                    if rich_edit_is_math_selected(&replace_editor) {
                        rich_edit_replace_math(&replace_editor, &MathExpression::new("y^2"));
                    }
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe delete", move || {
                    rich_edit_delete_selection(&delete_editor);
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe undo", move || {
                    rich_edit_undo(&undo_editor);
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe redo", move || {
                    rich_edit_redo(&redo_editor);
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe save", move || {
                    saved.set(Some(rich_edit_save_document_text(&save_editor)));
                }))
                .child(action("Probe clear", move || {
                    rich_edit_set_text(&clear_editor, "");
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe restore", move || {
                    if let Some(document) = saved.get() {
                        rich_edit_restore_document_text(&restore_editor, &document);
                    }
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe size 32", move || block_size.set(32.0)))
                .child(action("Probe size 16", move || block_size.set(16.0)))
                .child(action("Probe select formula", move || {
                    select_first_formula(&select_editor);
                    calls.set(calls.get() + 1);
                }))
                .child(action("Probe replace block", move || {
                    if rich_edit_is_math_selected(&block_replace_editor) {
                        rich_edit_replace_math(
                            &block_replace_editor,
                            &MathExpression::new(r"\frac{u}{v}")
                                .display_mode(MathDisplayMode::Block),
                        );
                    }
                    calls.set(calls.get() + 1);
                })),
        )
}

#[component]
fn MathBlockSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "Math",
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
        FluentAppRoot::of::<MathBlockSpecimen>(),
        FluentAppOptions {
            title: "Math".to_owned(),
            app_id: "dev.fluent.nsh.showcase.math".to_owned(),
            size: (920, 1180),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
