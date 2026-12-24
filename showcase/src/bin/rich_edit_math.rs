//! The RichEditBox math specimens: math mode, MathML, format conversion and
//! mode switching.
//!
//! The first two sections mirror the WinUI Gallery's Math Mode and Working
//! with MathML samples; the conversion and mode-switching sections are
//! extensions of this library and are labelled as such. Every button calls
//! the public rich edit helpers; nothing is a preset formula image.
//! `--probe` swaps the page for the fixture the native smoke test drives with
//! posted messages, UI Automation and PrintWindow.

use fluent_nsh::{
    controls::{
        ButtonAppearance, RichEditBoxSettings, RichEditMathMode, TextBoxSettings, fluent_button,
        fluent_rich_edit_box, fluent_text_box, fluent_toggle_switch, rich_edit_get_latex,
        rich_edit_get_mathml, rich_edit_get_unicode_math, rich_edit_insert_math_input,
        rich_edit_math_mode, rich_edit_plain_text, rich_edit_redo, rich_edit_restore_document_text,
        rich_edit_save_document_text, rich_edit_session, rich_edit_session_with_text,
        rich_edit_set_math_mode, rich_edit_set_mathml, rich_edit_set_text, rich_edit_undo,
    },
    math::MathInputSyntax,
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

fn title(text: &'static str) -> Prop<Option<SharedString>> {
    Prop::bind(move || Some(SharedString::from(text)))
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

/// A monospaced code area for MathML or a conversion output.
fn code(palette: Palette, content: impl Fn() -> String + 'static) -> impl IntoElement {
    text(content)
        .w_full()
        .font_family("Consolas")
        .text_size(px(12.0))
        .line_height(px(16.0))
        .text_color(move || palette.ink)
}

fn mode_name(mode: RichEditMathMode) -> &'static str {
    match mode {
        RichEditMathMode::NoMath => "NoMath",
        RichEditMathMode::MathOnly => "MathOnly",
        _ => "NoMath",
    }
}

/// The Gallery's own formula from Working with MathML, with its `mml:` prefix,
/// its block display and an explicit colour on every token.
fn gallery_mathml(colour: &str) -> String {
    format!(
        "<mml:math xmlns:mml=\"http://www.w3.org/1998/Math/MathML\" display=\"block\">\
         <mml:mi mathcolor=\"{0}\">x</mml:mi>\
         <mml:mo mathcolor=\"{0}\">∈</mml:mo>\
         <mml:mi mathcolor=\"{0}\">P</mml:mi>\
         <mml:mfenced><mml:mrow><mml:mi mathcolor=\"{0}\">A</mml:mi></mml:mrow></mml:mfenced>\
         <mml:mo mathcolor=\"{0}\">↔</mml:mo>\
         <mml:mi mathcolor=\"{0}\">x</mml:mi>\
         <mml:mo mathcolor=\"{0}\">⊆</mml:mo>\
         <mml:mi mathcolor=\"{0}\">A</mml:mi></mml:math>",
        colour
    )
}

fn gallery(palette: Palette, appearance: Signal<Appearance>) -> impl IntoElement {
    // 1. Math Mode, after the Gallery's MathModeExample.
    let math_editor = rich_edit_session();
    rich_edit_set_math_mode(&math_editor, RichEditMathMode::MathOnly);
    let math_tick = signal(0_u32);
    let math_status_editor = math_editor.clone();
    let math_state_reader = math_editor.clone();
    let math_box = fluent_rich_edit_box(
        title("Math mode"),
        math_editor.clone(),
        RichEditBoxSettings::new()
            .placeholder("Type 1/2, then Space")
            .font_size(16.0),
        move |_| math_tick.set(math_tick.get() + 1),
    )
    .h(px(140.0));

    // 2. Working with MathML, after WorkingMathmlRicheditbox.
    let ml_editor = rich_edit_session();
    rich_edit_set_math_mode(&ml_editor, RichEditMathMode::MathOnly);
    let ml_tick = signal(0_u32);
    let ml_error = signal(String::new());
    let ml_box = fluent_rich_edit_box(
        title("Math editor"),
        ml_editor.clone(),
        RichEditBoxSettings::new().font_size(16.0),
        move |_| ml_tick.set(ml_tick.get() + 1),
    )
    .h(px(140.0));
    let ml_reader = ml_editor.clone();
    let ml_code = computed(move || {
        let _ = ml_tick.get();
        match rich_edit_get_mathml(&ml_reader) {
            Ok(found) if !found.is_empty() => found,
            Ok(_) => String::from("<!-- No MathML content -->"),
            Err(error) => format!("<!-- {error} -->"),
        }
    });
    let ml_set_editor = ml_editor.clone();
    let ml_clear_editor = ml_editor.clone();

    // 3. Format conversion, an extension of this library.
    let convert_format = signal(0_u8);
    let convert_source = signal(String::from("\\frac{a+b}{c+d}"));
    let convert_error = signal(String::new());
    let convert_tick = signal(0_u32);
    let preview = rich_edit_session();
    rich_edit_set_math_mode(&preview, RichEditMathMode::MathOnly);
    let preview_run = preview.clone();
    let preview_latex = preview.clone();
    let preview_linear = preview.clone();
    let preview_mathml = preview.clone();
    let out_latex = computed(move || {
        let _ = convert_tick.get();
        rich_edit_get_latex(&preview_latex).unwrap_or_default()
    });
    let out_linear = computed(move || {
        let _ = convert_tick.get();
        rich_edit_get_unicode_math(&preview_linear).unwrap_or_default()
    });
    let out_mathml = computed(move || {
        let _ = convert_tick.get();
        rich_edit_get_mathml(&preview_mathml).unwrap_or_default()
    });

    // 4. Mode switching, an extension of this library.
    let switch_editor = rich_edit_session_with_text(
        "Rich text in NoMath mode.\nSwitch to MathOnly to type a formula.",
    );
    let switch_tick = signal(0_u32);
    let saved = signal(String::new());
    let switch_on = switch_editor.clone();
    let switch_off = switch_editor.clone();
    let switch_undo = switch_editor.clone();
    let switch_redo = switch_editor.clone();
    let switch_save = switch_editor.clone();
    let switch_restore = switch_editor.clone();
    let switch_reader = switch_editor.clone();
    let switch_mode_reader = switch_editor.clone();
    let switch_box = fluent_rich_edit_box(
        title("Mode switch"),
        switch_editor.clone(),
        RichEditBoxSettings::new().placeholder("Type here, change the mode, then Undo"),
        move |_| switch_tick.set(switch_tick.get() + 1),
    )
    .h(px(130.0));

    let row = move |children: Vec<AnyElement>| {
        let mut row = view().flex_row().flex_wrap().items_center().gap(px(4.0));
        for child in children {
            row = row.child(child);
        }
        row
    };

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(24.0))
        .child(example(
            palette,
            "WinUI Gallery's Math Mode: a RichEditBox in MathOnly. Type a linear expression such as 1/2, 4^2, x_1 or (a+b)/(c+d), then press Space to build it; type over a built formula to edit it linearly again.",
            view()
                .w_full()
                .flex_col()
                .items_start()
                .gap(px(8.0))
                .child(math_box)
                .child(status(palette, move || {
                    let _ = math_tick.get();
                    format!(
                        "{} · text = {:?} · MathML {}",
                        mode_name(rich_edit_math_mode(&math_state_reader)),
                        rich_edit_plain_text(&math_status_editor),
                        if rich_edit_get_mathml(&math_state_reader)
                            .map(|found| !found.is_empty())
                            .unwrap_or(false)
                        {
                            "ready"
                        } else {
                            "none"
                        }
                    )
                }))
                .child(status(palette, || {
                    String::from("UnicodeMath reference: 1/2 · 4^2 · x_1 · (a+b)/(c+d)")
                })),
        ))
        .child(example(
            palette,
            "WinUI Gallery's Working with MathML: Set MathML fills the editor with the Gallery's formula (its mathcolor follows the theme, as the Gallery's does); the MathML below refreshes after every change and after the editor is cleared.",
            view()
                .w_full()
                .flex_col()
                .items_start()
                .gap(px(8.0))
                .child(ml_box)
                .child(row(vec![
                    action("Set MathML", move || {
                        let colour = if appearance.get() == Appearance::Dark {
                            "#FFFFFF"
                        } else {
                            "#000000"
                        };
                        match rich_edit_set_mathml(&ml_set_editor, &gallery_mathml(colour)) {
                            Ok(_) => ml_error.set(String::new()),
                            Err(error) => ml_error.set(format!("SetMathML: {error}")),
                        }
                    })
                    .into_element(),
                    action("Clear formula", move || {
                        rich_edit_set_text(&ml_clear_editor, "");
                    })
                    .into_element(),
                ]))
                .child(status(palette, move || {
                    let _ = ml_tick.get();
                    let message = ml_error.get();
                    if message.is_empty() {
                        format!( "MathML: {} characters", ml_code.get().len())
                    } else {
                        message
                    }
                }))
                .child(code(palette, move || ml_code.get())),
        ))
        .child(example(
            palette,
            "Library extension — format conversion: choose LaTeX, UnicodeMath or MathML, edit the input, then Convert. The preview is a real MathOnly RichEditBox; the three outputs are read back from it. Copy puts one output on the clipboard.",
            view()
                .w_full()
                .flex_col()
                .items_start()
                .gap(px(8.0))
                .child(
                    fluent_text_box(
                        title("Input formula"),
                        convert_source,
                        TextBoxSettings::default()
                            .multiline(true)
                            .font_family("Consolas")
                            .font_size(14.0)
                            .min_width(520.0),
                        move |value| convert_source.set(value.to_string()),
                    )
                    .w_full(),
                )
                .child(row(vec![
                    action("LaTeX", move || convert_format.set(0)).into_element(),
                    action("UnicodeMath", move || convert_format.set(1)).into_element(),
                    action("MathML", move || convert_format.set(2)).into_element(),
                    action("Convert", move || {
                        let syntax = match convert_format.get() {
                            1 => MathInputSyntax::UnicodeMath,
                            2 => MathInputSyntax::MathMl,
                            _ => MathInputSyntax::Latex,
                        };
                        rich_edit_set_text(&preview_run, "");
                        match rich_edit_insert_math_input(
                            &preview_run,
                            convert_source.get().as_str(),
                            syntax,
                        ) {
                            Ok(true) => convert_error.set(String::new()),
                            Ok(false) => {
                                convert_error.set(String::from("the formula could not be inserted"))
                            }
                            Err(error) => convert_error.set(error.to_string()),
                        }
                        convert_tick.set(convert_tick.get() + 1);
                    })
                    .into_element(),
                ]))
                .child(status(palette, move || {
                    let _ = convert_tick.get();
                    let chosen = match convert_format.get() {
                        1 => "UnicodeMath",
                        2 => "MathML",
                        _ => "LaTeX",
                    };
                    let message = convert_error.get();
                    if message.is_empty() {
                        format!("Input format: {chosen}")
                    } else {
                        format!("Input format: {chosen} · error: {message}")
                    }
                }))
                .child(
                    view()
                        .w_full()
                        .child(
                            fluent_rich_edit_box(
                                title("Preview"),
                                preview.clone(),
                                RichEditBoxSettings::new().font_size(16.0),
                                move |_| convert_tick.set(convert_tick.get() + 1),
                            )
                            .h(px(130.0)),
                        ),
                )
                .child(output_row(palette, "LaTeX output", move || out_latex.get()))
                .child(output_row(palette, "UnicodeMath output", move || out_linear.get()))
                .child(output_row(palette, "MathML output", move || out_mathml.get())),
        ))
        .child(example(
            palette,
            "Library extension — mode switching: NoMath keeps rich text; MathOnly reads typing as math. Switching mode clears the content, the selection and the undo history, as WinUI's SetMathMode does; setting the mode that is already set keeps everything.",
            view()
                .w_full()
                .flex_col()
                .items_start()
                .gap(px(8.0))
                .child(switch_box)
                .child(row(vec![
                    action("NoMath", move || {
                        rich_edit_set_math_mode(&switch_off, RichEditMathMode::NoMath);
                        switch_tick.set(switch_tick.get() + 1);
                    })
                    .into_element(),
                    action("MathOnly", move || {
                        rich_edit_set_math_mode(&switch_on, RichEditMathMode::MathOnly);
                        switch_tick.set(switch_tick.get() + 1);
                    })
                    .into_element(),
                    action("Undo", move || {
                        rich_edit_undo(&switch_undo);
                        switch_tick.set(switch_tick.get() + 1);
                    })
                    .into_element(),
                    action("Redo", move || {
                        rich_edit_redo(&switch_redo);
                        switch_tick.set(switch_tick.get() + 1);
                    })
                    .into_element(),
                    action("Save", move || {
                        saved.set(rich_edit_save_document_text(&switch_save));
                        switch_tick.set(switch_tick.get() + 1);
                    })
                    .into_element(),
                    action("Restore", move || {
                        rich_edit_restore_document_text(&switch_restore, &saved.get());
                        switch_tick.set(switch_tick.get() + 1);
                    })
                    .into_element(),
                ]))
                .child(status(palette, move || {
                    let _ = switch_tick.get();
                    format!(
                        "{} · text = {:?} · saved = {} bytes",
                        mode_name(rich_edit_math_mode(&switch_mode_reader)),
                        rich_edit_plain_text(&switch_reader),
                        saved.get().len(),
                    )
                })),
        ))
}

fn output_row(
    palette: Palette,
    label: &'static str,
    content: impl Fn() -> String + Clone + 'static,
) -> impl IntoElement {
    let copier = content.clone();
    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(4.0))
        .child(
            text(SharedString::from(label))
                .text_size(px(13.0))
                .text_color(move || palette.muted),
        )
        .child(code(palette, content))
        .child(action("Copy", move || {
            // The write is dispatched when the answer is asked for; the
            // answer (whether the clipboard took it) is not needed here.
            drop(set_clipboard_text(copier()));
        }))
}

const PROBE_FRACTION: &str = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\"><mfrac><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mrow><mi>c</mi><mo>+</mo><mi>d</mi></mrow></mfrac></math>";
const PROBE_SUPERSCRIPT: &str = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\"><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup><mo>=</mo><msup><mi>z</mi><mn>2</mn></msup></math>";
const PROBE_RADICAL: &str = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\"><msqrt><mrow><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup></mrow></msqrt></math>";
const PROBE_MATRIX: &str = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\"><mrow><mo>(</mo><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable><mo>)</mo></mrow></math>";

fn probe_page(palette: Palette) -> View {
    // Real typing: the smoke script posts WM_CHAR into this empty MathOnly box.
    let math = rich_edit_session();
    rich_edit_set_math_mode(&math, RichEditMathMode::MathOnly);
    let math_calls = signal(0_u32);
    let math_box = fluent_rich_edit_box(
        title("Probe math"),
        math.clone(),
        RichEditBoxSettings::new()
            .placeholder("Type a formula")
            .font_size(16.0),
        move |_| math_calls.set(math_calls.get() + 1),
    )
    .h(px(96.0));
    let math_state = math.clone();
    let math_undo = math.clone();
    let math_redo = math.clone();
    let math_clear = math.clone();

    // SetMathML/GetMathML: the status reports the length of the code the
    // editor returns, so the script can see that the code area refreshed.
    let ml = rich_edit_session();
    rich_edit_set_math_mode(&ml, RichEditMathMode::MathOnly);
    let ml_calls = signal(0_u32);
    let ml_box = fluent_rich_edit_box(
        title("Probe MathML"),
        ml.clone(),
        RichEditBoxSettings::new().font_size(16.0),
        move |_| ml_calls.set(ml_calls.get() + 1),
    )
    .h(px(116.0));
    let ml_state = ml.clone();
    let ml_set = ml.clone();
    let ml_clear = ml.clone();

    // The painted structure of one formula at a time: the script captures
    // the box after each button and measures the ink around the bar,
    // above the baseline, under the radical and in the matrix cells.
    let shapes = rich_edit_session();
    rich_edit_set_math_mode(&shapes, RichEditMathMode::MathOnly);
    let shapes_name = signal(String::new());
    let shapes_tick = signal(0_u32);
    let shapes_box = fluent_rich_edit_box(
        title("Probe shapes"),
        shapes.clone(),
        RichEditBoxSettings::new().font_size(18.0),
        move |_| shapes_tick.set(shapes_tick.get() + 1),
    )
    .h(px(130.0));
    let shape_reader = shapes.clone();
    let shapes_buttons = [
        ("Shapes: fraction", "fraction", PROBE_FRACTION),
        ("Shapes: superscript", "superscript", PROBE_SUPERSCRIPT),
        ("Shapes: radical", "radical", PROBE_RADICAL),
        ("Shapes: matrix", "matrix", PROBE_MATRIX),
    ]
    .map(|(label, name, formula)| {
        let editor = shapes.clone();
        let shown = shapes_name;
        let tick = shapes_tick;
        action(label, move || {
            // A fresh document each time, so the script always measures one
            // formula and never a second one appended below the first.
            rich_edit_set_text(&editor, "");
            if rich_edit_set_mathml(&editor, formula).is_ok() {
                shown.set(name.to_owned());
            }
            tick.set(tick.get() + 1);
        })
        .into_element()
    });

    // Mode switching over one session with a second, read-only view so the
    // script can see that both views clear and agree.
    let mode_editor = rich_edit_session_with_text("Mode probe body");
    let mode_tick = signal(0_u32);
    let saved = signal(String::new());
    let mode_box = fluent_rich_edit_box(
        title("Probe mode"),
        mode_editor.clone(),
        RichEditBoxSettings::new(),
        move |_| mode_tick.set(mode_tick.get() + 1),
    )
    .h(px(96.0));
    let shared_box = fluent_rich_edit_box(
        title("Probe shared view"),
        mode_editor.clone(),
        RichEditBoxSettings::new().readonly(true),
        move |_| {},
    )
    .h(px(48.0));
    // A disabled math editor still holds a formula; typing must not reach it
    // and the change callback must not fire without a document change.
    let locked_editor = rich_edit_session();
    rich_edit_set_math_mode(&locked_editor, RichEditMathMode::MathOnly);
    let _ = rich_edit_set_mathml(&locked_editor, PROBE_SUPERSCRIPT);
    let locked_calls = signal(0_u32);
    let locked_box = fluent_rich_edit_box(
        title("Probe locked"),
        locked_editor.clone(),
        RichEditBoxSettings::new().disabled(true),
        move |_| locked_calls.set(locked_calls.get() + 1),
    )
    .h(px(48.0));
    let mode_state = mode_editor.clone();
    let locked_state = locked_editor.clone();
    let mode_on = mode_editor.clone();
    let mode_off = mode_editor.clone();
    let mode_undo = mode_editor.clone();
    let mode_redo = mode_editor.clone();
    let mode_save = mode_editor.clone();
    let mode_restore = mode_editor.clone();

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .child(view().w(px(620.0)).child(math_box))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(4.0))
                .child(action("Math undo", move || {
                    rich_edit_undo(&math_undo);
                    math_calls.set(math_calls.get() + 1);
                }))
                .child(action("Math redo", move || {
                    rich_edit_redo(&math_redo);
                    math_calls.set(math_calls.get() + 1);
                }))
                .child(action("Math clear", move || {
                    rich_edit_set_text(&math_clear, "");
                    math_calls.set(math_calls.get() + 1);
                })),
        )
        .child(status(palette, move || {
            let _ = math_calls.get();
            format!(
                "probe math = {:?}; calls = {}; formula = {}",
                rich_edit_plain_text(&math_state),
                math_calls.get(),
                if rich_edit_get_mathml(&math_state)
                    .map(|found| !found.is_empty())
                    .unwrap_or(false)
                {
                    "yes"
                } else {
                    "no"
                }
            )
        }))
        .child(view().w(px(620.0)).child(ml_box))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(4.0))
                .child(action("Probe set fraction", move || {
                    let _ = rich_edit_set_mathml(&ml_set, PROBE_FRACTION);
                    ml_calls.set(ml_calls.get() + 1);
                }))
                .child(action("Probe clear MathML", move || {
                    rich_edit_set_text(&ml_clear, "");
                    ml_calls.set(ml_calls.get() + 1);
                })),
        )
        .child(status(palette, move || {
            let _ = ml_calls.get();
            let code = rich_edit_get_mathml(&ml_state).unwrap_or_default();
            format!(
                "probe mathml = {} chars; fractions = {}; calls = {}",
                code.len(),
                code.matches("<mfrac>").count(),
                ml_calls.get(),
            )
        }))
        .child(view().w(px(620.0)).child(shapes_box))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(4.0))
                .children(shapes_buttons),
        )
        .child(status(palette, move || {
            let _ = shapes_tick.get();
            format!(
                "probe shapes = {}; mathml = {}",
                shapes_name.get(),
                if rich_edit_get_mathml(&shape_reader)
                    .map(|found| !found.is_empty())
                    .unwrap_or(false)
                {
                    "yes"
                } else {
                    "no"
                }
            )
        }))
        .child(view().w(px(620.0)).child(mode_box))
        .child(
            view()
                .w(px(620.0))
                .flex_row()
                .gap(px(8.0))
                .child(view().w(px(300.0)).child(shared_box))
                .child(view().w(px(300.0)).child(locked_box)),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(4.0))
                .child(action("Probe MathOnly", move || {
                    rich_edit_set_math_mode(&mode_on, RichEditMathMode::MathOnly);
                    mode_tick.set(mode_tick.get() + 1);
                }))
                .child(action("Probe NoMath", move || {
                    rich_edit_set_math_mode(&mode_off, RichEditMathMode::NoMath);
                    mode_tick.set(mode_tick.get() + 1);
                }))
                .child(action("Probe undo", move || {
                    rich_edit_undo(&mode_undo);
                    mode_tick.set(mode_tick.get() + 1);
                }))
                .child(action("Probe redo", move || {
                    rich_edit_redo(&mode_redo);
                    mode_tick.set(mode_tick.get() + 1);
                }))
                .child(action("Probe save", move || {
                    saved.set(rich_edit_save_document_text(&mode_save));
                    mode_tick.set(mode_tick.get() + 1);
                }))
                .child(action("Probe restore", move || {
                    rich_edit_restore_document_text(&mode_restore, &saved.get());
                    mode_tick.set(mode_tick.get() + 1);
                })),
        )
        .child(status(palette, move || {
            let _ = mode_tick.get();
            format!(
                "probe mode = {}; text = {:?}; saved = {} bytes; locked = {:?}; locked calls = {}",
                mode_name(rich_edit_math_mode(&mode_state)),
                rich_edit_plain_text(&mode_state),
                saved.get().len(),
                rich_edit_plain_text(&locked_state),
                locked_calls.get(),
            )
        }))
}

#[component]
fn RichEditMathSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "RichEditBox math",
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
                    .child(gallery(palette, appearance)),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<RichEditMathSpecimen>(),
        FluentAppOptions {
            title: "RichEditBox math".to_owned(),
            app_id: "dev.fluent.nsh.showcase.rich-edit-math".to_owned(),
            size: (900, 1200),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
