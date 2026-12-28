//! Structured math editing specimens for RichEditBox (Phase 3).
//!
//! Click inside a formula and the caret stands on a real structure position:
//! numerator, denominator, radicand, script, limit or a matrix cell. The
//! caret, selection and hit test all come from the formula's own layout; the
//! document holds one canonical LaTeX source. The samples cover the structures
//! the editor can build today, a live format readout and a small command
//! toolbar (this library's demo, not a WinUI default toolbar).
//! `--probe` swaps the page for the fixture the native smoke test drives with
//! posted window messages, UI Automation and PrintWindow.

use fluent_nsh::{
    controls::{
        ButtonAppearance, MathCommand, RichEditBoxSettings, RichEditMathMode, fluent_button,
        fluent_rich_edit_box, rich_edit_get_latex, rich_edit_get_mathml,
        rich_edit_get_unicode_math, rich_edit_insert_math, rich_edit_insert_math_input,
        rich_edit_is_editing_math, rich_edit_math_caret, rich_edit_math_command,
        rich_edit_math_mode, rich_edit_math_source, rich_edit_math_wake, rich_edit_plain_text,
        rich_edit_redo, rich_edit_restore_document_text, rich_edit_save_document_text,
        rich_edit_session, rich_edit_session_with_text, rich_edit_set_math_mode,
        rich_edit_set_mathml, rich_edit_set_selection, rich_edit_set_text, rich_edit_undo,
    },
    math::{
        MathExpression, MathGeometry, MathInputSyntax, StructureKind, WrapKind, expression_of,
        is_math_node,
    },
    theme::{Appearance, FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_base::rich_editor::view::EditorSession;
use nsh_core::prelude::*;

fn title(text: &'static str) -> Prop<Option<SharedString>> {
    Prop::bind(move || Some(SharedString::from(text)))
}

fn action(label: &'static str, run: impl Fn() + 'static) -> impl IntoElement {
    fluent_button(label, ButtonAppearance::Subtle, false, run)
}

fn section(
    palette: Palette,
    heading: &'static str,
    description: &'static str,
    children: Vec<AnyElement>,
) -> AnyElement {
    let mut body = view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .child(
            text(heading)
                .text_size(px(20.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || palette.ink),
        )
        .child(
            text(description)
                .w_full()
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || palette.muted),
        );
    for child in children {
        body = body.child(child);
    }
    body.into_element()
}

fn readout(palette: Palette, content: impl Fn() -> String + 'static) -> AnyElement {
    text(content)
        .w_full()
        .font_family("Consolas")
        .text_size(px(13.0))
        .line_height(px(18.0))
        .text_color(move || palette.ink)
        .into_element()
}

fn status_text(palette: Palette, content: impl Fn() -> String + 'static) -> AnyElement {
    text(content)
        .w_full()
        .font_family("Consolas")
        .text_size(px(12.0))
        .line_height(px(16.0))
        .text_color(move || palette.muted)
        .into_element()
}

/// A fresh session holding one formula, loaded from LaTeX through the same
/// reader the public API uses so the fixture has to round-trip.
fn formula_session(latex: &str) -> EditorSession {
    let session = rich_edit_session();
    let inserted = rich_edit_insert_math_input(&session, latex, MathInputSyntax::Latex)
        .expect("the sample formula reads as LaTeX");
    assert!(inserted, "the sample formula was inserted");
    session
}

fn caret_readout(editor: &EditorSession) -> String {
    match rich_edit_math_caret(editor) {
        Some((pos, selection)) => format!("caret at {pos}: {}", selection.head),
        None => "caret outside any formula".to_owned(),
    }
}

const BASIC_SOURCE: &str = r"\frac{a+b}{2}+\sqrt{x^{2}+y^{2}}";
const FRACTION_ROOT_SOURCE: &str = r"\frac{x^{2}+1}{\sqrt{y}}";
const LARGE_SOURCE: &str =
    r"\frac{\int_{0}^{1} x^{2} \\, dx}{\sum_{i=1}^{n} i} + \sqrt[3]{\frac{a+b}{c+d}}";
const MATRIX_TWO_SOURCE: &str = r"\begin{pmatrix}a&b\\c&d\end{pmatrix}";
const MATRIX_THREE_SOURCE: &str = r"\begin{pmatrix}a&b&c\\d&e&f\\g&h&i\end{pmatrix}";
const MATRIX_WIDE_SOURCE: &str = r"\begin{pmatrix}a&b&c\\d&e&f\end{pmatrix}";
const TOOLBAR_SOURCE: &str = r"\frac{a}{b}+x^{2}";
const PROBE_X: &str = "x";
const PROBE_SUM: &str = "a+b";
const PROBE_FRACTION: &str = r"\frac{a}{b}";
const PROBE_NESTED: &str = r"\frac{a+\frac{b}{c}}{d}";
const PROBE_ROOT: &str = r"\sqrt{x^{2}+y^{2}}";
const PROBE_SUP: &str = r"x^{2}";
const PROBE_MATRIX: &str = r"\begin{pmatrix}a&b\\c&d\end{pmatrix}";
const PROBE_MATHML: &str = "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup></math>";

/// One live formula with its source and caret under it.
fn formula_show(
    palette: Palette,
    heading: &'static str,
    description: &'static str,
    source: &str,
    height: f32,
) -> AnyElement {
    let editor = formula_session(source);
    let tick = signal(0_u32);
    let read = editor.clone();
    let caret_editor = editor.clone();
    let field = fluent_rich_edit_box(
        title(heading),
        editor.clone(),
        RichEditBoxSettings::new().font_size(16.0),
        move |_| tick.set(tick.get() + 1),
    )
    .h(px(height));
    let wake = rich_edit_math_wake(&editor);
    let line = readout(palette, move || {
        let _ = tick.get();
        if let Some(wake) = wake {
            let _ = wake.get();
        }
        let source = rich_edit_get_latex(&read).unwrap_or_else(|_| rich_edit_plain_text(&read));
        format!("source: {source}   {}", caret_readout(&caret_editor))
    });
    section(
        palette,
        heading,
        description,
        vec![field.into_element(), line],
    )
}

fn matrix_block(
    palette: Palette,
    heading: &'static str,
    description: &'static str,
    source: &str,
    undo_label: &'static str,
    redo_label: &'static str,
) -> AnyElement {
    let editor = formula_session(source);
    let tick = signal(0_u32);
    let caret_editor = editor.clone();
    let field = fluent_rich_edit_box(
        title(heading),
        editor.clone(),
        RichEditBoxSettings::new().font_size(16.0),
        move |_| tick.set(tick.get() + 1),
    )
    .h(px(150.0));
    let wake = rich_edit_math_wake(&editor);
    let undo_editor = editor.clone();
    let redo_editor = editor.clone();
    let buttons = view()
        .flex_row()
        .gap(px(6.0))
        .child(action(undo_label, move || {
            rich_edit_undo(&undo_editor);
        }))
        .child(action(redo_label, move || {
            rich_edit_redo(&redo_editor);
        }));
    let line = readout(palette, move || {
        let _ = tick.get();
        if let Some(wake) = wake {
            let _ = wake.get();
        }
        caret_readout(&caret_editor).to_string()
    });
    section(
        palette,
        heading,
        description,
        vec![field.into_element(), buttons.into_element(), line],
    )
}

fn mixed_session() -> EditorSession {
    let session = rich_edit_session_with_text("根据公式 ");
    let prefix = "根据公式 ";
    let len = prefix.encode_utf16().count();
    rich_edit_set_selection(&session, len as u32, len as u32);
    let inserted = rich_edit_insert_math(&session, &MathExpression::new("E=mc^2"));
    assert!(inserted, "the mixed sample inserts its formula");
    rich_edit_set_selection(&session, (len + 1) as u32, (len + 1) as u32);
    let state = session.state();
    let mut tr = state.tr();
    tr.insert_text("，可以得到……", None, None);
    let _ = session.dispatch(tr);
    session
}

fn mixed_sample(palette: Palette) -> AnyElement {
    let editor = mixed_session();
    let tick = signal(0_u32);
    let read = editor.clone();
    let field = fluent_rich_edit_box(
        title("Mixed text and formula"),
        editor.clone(),
        RichEditBoxSettings::new().font_size(16.0),
        move |_| tick.set(tick.get() + 1),
    )
    .h(px(110.0));
    let wake = rich_edit_math_wake(&editor);
    let line = readout(palette, move || {
        let _ = tick.get();
        if let Some(wake) = wake {
            let _ = wake.get();
        }
        format!(
            "plain: {}   {}",
            rich_edit_plain_text(&read),
            caret_readout(&read)
        )
    });
    section(
        palette,
        "5 · Mixed text and formula",
        "The formula sits in the flow of the paragraph. Edit the text before and after it, or click the formula and edit its numerator; Escape returns to the text without touching it.",
        vec![field.into_element(), line],
    )
}

fn formats_sample(palette: Palette) -> AnyElement {
    let editor = rich_edit_session();
    rich_edit_set_math_mode(&editor, RichEditMathMode::MathOnly);
    let inserted =
        rich_edit_insert_math_input(&editor, FRACTION_ROOT_SOURCE, MathInputSyntax::Latex)
            .expect("the format sample reads as LaTeX");
    assert!(inserted, "the format sample inserts its formula");
    let tick = signal(0_u32);
    let a = editor.clone();
    let b = editor.clone();
    let c = editor.clone();
    let d = editor.clone();
    let field = fluent_rich_edit_box(
        title("Formula for export"),
        editor,
        RichEditBoxSettings::new().font_size(16.0),
        move |_| tick.set(tick.get() + 1),
    )
    .h(px(110.0));
    let none = || "(no single current formula)".to_owned();
    let lines = vec![
        readout(palette, move || {
            let _ = tick.get();
            format!(
                "LaTeX:     {}",
                rich_edit_get_latex(&a).unwrap_or_else(|_| none())
            )
        }),
        readout(palette, move || {
            let _ = tick.get();
            format!(
                "MathML:    {}",
                rich_edit_get_mathml(&b).unwrap_or_else(|_| none())
            )
        }),
        readout(palette, move || {
            let _ = tick.get();
            format!(
                "Unicode:   {}",
                rich_edit_get_unicode_math(&c).unwrap_or_else(|_| none())
            )
        }),
        readout(palette, move || {
            let _ = tick.get();
            format!("Document:  {}", rich_edit_plain_text(&d))
        }),
    ];
    let mut children = vec![field.into_element()];
    children.extend(lines);
    section(
        palette,
        "6 · Live format output",
        "Every line is computed from the current document node on each change: the LaTeX the node stores, its MathML 3 export, its linear UnicodeMath and the plain text a RichTextBlock would show. The getters never edit the document. The session runs in MathOnly mode because MathML export is a math-mode call, as in WinUI.",
        children,
    )
}

fn toolbar_sample(palette: Palette) -> AnyElement {
    let editor = formula_session(TOOLBAR_SOURCE);
    let tick = signal(0_u32);
    let read = editor.clone();
    let caret_editor = editor.clone();
    let saved = signal(String::new());
    let field = fluent_rich_edit_box(
        title("Command toolbar"),
        editor.clone(),
        RichEditBoxSettings::new().font_size(16.0),
        move |_| tick.set(tick.get() + 1),
    )
    .h(px(120.0));
    let wake = rich_edit_math_wake(&editor);
    let button = |label: &'static str, command: MathCommand| -> AnyElement {
        let e = editor.clone();
        action(label, move || {
            rich_edit_math_command(&e, command);
        })
        .into_element()
    };
    let row1 = view()
        .flex_row()
        .gap(px(6.0))
        .child(button(
            "Fraction",
            MathCommand::Structure(StructureKind::Fraction),
        ))
        .child(button(
            "Root",
            MathCommand::Structure(StructureKind::SquareRoot),
        ))
        .child(button(
            "Superscript",
            MathCommand::Wrap(WrapKind::Superscript),
        ))
        .child(button("Subscript", MathCommand::Wrap(WrapKind::Subscript)));
    let row2 = view()
        .flex_row()
        .gap(px(6.0))
        .child(button(
            "Integral",
            MathCommand::Structure(StructureKind::Integral),
        ))
        .child(button("Sum", MathCommand::Structure(StructureKind::Sum)))
        .child(button(
            "Matrix",
            MathCommand::Structure(StructureKind::Matrix {
                rows: 2,
                columns: 2,
            }),
        ))
        .child(button("Add row", MathCommand::AddMatrixRow))
        .child(button("Add column", MathCommand::AddMatrixColumn));
    let undo_editor = editor.clone();
    let redo_editor = editor.clone();
    let clear_editor = editor.clone();
    let save_editor = editor.clone();
    let restore_editor = editor.clone();
    let saved_for_restore = saved;
    let row3 = view()
        .flex_row()
        .gap(px(6.0))
        .child(action("Undo", move || {
            rich_edit_undo(&undo_editor);
        }))
        .child(action("Redo", move || {
            rich_edit_redo(&redo_editor);
        }))
        .child(action("Clear", move || {
            rich_edit_set_text(&clear_editor, "");
        }))
        .child(action("Save", move || {
            saved.set(rich_edit_save_document_text(&save_editor));
        }))
        .child(action("Restore", move || {
            let _ = rich_edit_restore_document_text(&restore_editor, &saved_for_restore.get());
        }));
    let line = readout(palette, move || {
        let _ = tick.get();
        if let Some(wake) = wake {
            let _ = wake.get();
        }
        format!(
            "{}   {}   saved {} bytes",
            rich_edit_get_latex(&read).unwrap_or_else(|_| rich_edit_plain_text(&read)),
            caret_readout(&caret_editor),
            saved.get().len()
        )
    });
    section(
        palette,
        "7 · Command toolbar",
        "This library's demo toolbar, not a WinUI RichEditBox default. Click inside the formula first, then: Fraction, Root and the integral/sum insert a new structure at the caret; Superscript and Subscript wrap the item before it; Matrix inserts a 2×2 matrix and Add row/column grow the matrix the caret is in. Undo and Redo are the session's own history, so slider-free one-step undo holds for every button.",
        vec![
            field.into_element(),
            row1.into_element(),
            row2.into_element(),
            row3.into_element(),
            line,
        ],
    )
}

fn gallery(palette: Palette) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(24.0))
        .child(formula_show(
            palette,
            "1 · Basic structured editing",
            "Click any part of the formula and type: the caret stops on real positions, not on LaTeX source characters. The line under each sample shows the document's stored source and where the structured caret is.",
            BASIC_SOURCE,
            110.0,
        ))
        .child(formula_show(
            palette,
            "2 · Fraction and root",
            "A fraction over a square root. Click the numerator, the denominator the radicand or the superscript; Down/Up move between bands and Tab visits the next slot.",
            FRACTION_ROOT_SOURCE,
            130.0,
        ))
        .child(formula_show(
            palette,
            "3 · Large structures",
            "An integral with limits, a sum with limits, a nested fraction and a cube root. Click into a limit or the integrand and type; Tab walks the slots and Shift+Tab walks back.",
            LARGE_SOURCE,
            190.0,
        ))
        .child(matrix_block(
            palette,
            "4a · Matrix 2×2",
            "Click a cell and type. Up/Down keep the horizontal position and move between rows; Tab moves to the next cell and Shift+Tab returns. These buttons are the session's Undo and Redo.",
            MATRIX_TWO_SOURCE,
            "Undo matrix",
            "Redo matrix",
        ))
        .child(matrix_block(
            palette,
            "4b · Matrix 3×3",
            "The same matrix editing at 3×3: tap the Tab key to walk cells, or click any cell directly.",
            MATRIX_THREE_SOURCE,
            "Undo 3x3",
            "Redo 3x3",
        ))
        .child(matrix_block(
            palette,
            "4c · Matrix 2×3",
            "A non-square matrix: rows and columns are both real structure, so Tab wraps to the next row and Up/Down stay inside the column.",
            MATRIX_WIDE_SOURCE,
            "Undo wide",
            "Redo wide",
        ))
        .child(mixed_sample(palette))
        .child(formats_sample(palette))
        .child(toolbar_sample(palette))
}

fn load_probe(probe: &EditorSession, source: &str) {
    rich_edit_set_text(probe, "");
    let inserted = rich_edit_insert_math_input(probe, source, MathInputSyntax::Latex)
        .expect("the probe formula reads as LaTeX");
    assert!(inserted, "the probe formula was inserted");
}

fn load_mixed(probe: &EditorSession) {
    rich_edit_set_text(probe, "");
    // The formula leads the paragraph so the native probe can address its
    // leftmost inline box without depending on prose glyph measurement.
    let _ = rich_edit_insert_math(probe, &MathExpression::new(r"\frac{a}{b}"));
    let state = probe.state();
    let mut tr = state.tr();
    tr.insert_text(", so the energy is known.", None, None);
    let _ = probe.dispatch(tr);
}

fn probe_caret_text(probe: &EditorSession) -> String {
    match rich_edit_math_caret(probe) {
        Some((pos, selection)) => format!(
            "probe caret: pos={pos} anchor={} head={} collapsed={} editing={}",
            selection.anchor,
            selection.head,
            selection.is_collapsed(),
            rich_edit_is_editing_math(probe)
        ),
        None => "probe caret: none".to_owned(),
    }
}

fn probe_input_text(probe: &EditorSession) -> String {
    match rich_edit_math_source(probe) {
        Some((source, syntax)) => format!("{}|{}", syntax.as_str(), source),
        None => "none".to_owned(),
    }
}

fn probe_geometry_text(probe: &EditorSession) -> String {
    let state = probe.state();
    let doc = state.doc();
    let mut found: Option<(usize, MathExpression)> = None;
    doc.nodes_between(0, doc.content().size(), &mut |node, offset, _, _| {
        if found.is_none() && is_math_node(node) {
            if let Some(expression) = expression_of(node) {
                found = Some((offset, expression));
            }
            return false;
        }
        true
    });
    let Some((pos, expression)) = found else {
        return "probe geom: none".to_owned();
    };
    let Ok(geometry) = MathGeometry::of(&expression, 16.0) else {
        return "probe geom: error".to_owned();
    };
    // node_rect describes a block; an inline formula starts at the caret
    // boundary before its node. Both are in content coordinates here.
    // nodes_between reports an inline child relative to its container; the
    // view's coordinate calls take the document position of that child.
    let pos = (pos.saturating_sub(1)..=pos + 1)
        .find(|at| {
            probe
                .state()
                .doc()
                .node_at(*at)
                .is_some_and(|node| is_math_node(&node))
        })
        .unwrap_or(pos);
    let origin = probe
        // At a soft wrap, use the line that starts with the math node.
        .coords_at_pos(pos, 1)
        .or_else(|| probe.node_rect(pos))
        .map(|rect| (rect.origin.x.0 as f64, rect.origin.y.0 as f64))
        .unwrap_or((0.0, 0.0));
    let (ox, oy) = origin;
    let baseline = geometry.baseline();
    let stops = geometry
        .stops()
        .iter()
        .map(|stop| {
            let cx = ox + stop.x + 0.5;
            let cy = oy + baseline - stop.top + (stop.top + stop.bottom) / 2.0;
            format!(
                "{}|{}|{cx:.1}|{cy:.1}|{:.1}|{:.1}|{:.1}",
                stop.position,
                stop.slot,
                stop.top + stop.bottom,
                stop.size,
                ox + stop.x
            )
        })
        .collect::<Vec<_>>()
        .join(";");
    let slots = geometry
        .slots()
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            format!(
                "{}|{:?}|{:.1}|{:.1}|{:.1}|{:.1}",
                index,
                slot.steps,
                ox + slot.x,
                oy + baseline - slot.top,
                slot.width,
                slot.top + slot.bottom
            )
        })
        .collect::<Vec<_>>()
        .join(";");
    format!(
        "probe geom: origin={ox:.1},{oy:.1} size={:.1},{:.1} baseline={baseline:.1} stops={stops} slots={slots}",
        geometry.width(),
        geometry.height()
    )
}

fn mode_text(mode: RichEditMathMode) -> &'static str {
    match mode {
        RichEditMathMode::NoMath => "nomath",
        _ => "mathonly",
    }
}

fn probe_page(palette: Palette) -> AnyElement {
    let probe = rich_edit_session();
    load_probe(&probe, PROBE_FRACTION);
    let tick = signal(0_u32);
    let locked = signal(false);
    let disabled = signal(false);
    let saved = signal(String::new());
    let editor = fluent_rich_edit_box(
        title("Probe editor"),
        probe.clone(),
        RichEditBoxSettings::new()
            .font_size(16.0)
            .readonly(locked)
            .disabled(disabled),
        move |_| tick.set(tick.get() + 1),
    )
    .h(px(150.0));
    let wake = rich_edit_math_wake(&probe);

    let load = |label: &'static str, source: &'static str| -> AnyElement {
        let e = probe.clone();
        action(label, move || load_probe(&e, source)).into_element()
    };
    let row1 = view()
        .flex_row()
        .gap(px(6.0))
        .child(load("Probe x", PROBE_X))
        .child(load("Probe sum", PROBE_SUM))
        .child(load("Probe fraction", PROBE_FRACTION))
        .child(load("Probe nested", PROBE_NESTED))
        .child(load("Probe root", PROBE_ROOT))
        .child(load("Probe sup", PROBE_SUP));
    let mixed_editor = probe.clone();
    let clear_editor = probe.clone();
    let mode_editor = probe.clone();
    let nomath_editor = probe.clone();
    let row2 = view()
        .flex_row()
        .gap(px(6.0))
        .child(load("Probe matrix", PROBE_MATRIX))
        .child(action("Probe mixed", move || {
            load_mixed(&mixed_editor);
            // The fixture is assembled through raw dispatches; announce its
            // final state so every probe readout recomputes after the text.
            tick.set(tick.get() + 1);
        }))
        .child(action("Probe clear", move || {
            rich_edit_set_text(&clear_editor, "")
        }))
        .child(action("Probe nomath", move || {
            rich_edit_set_math_mode(&nomath_editor, RichEditMathMode::NoMath);
        }))
        .child(action("Probe mathonly", move || {
            rich_edit_set_math_mode(&mode_editor, RichEditMathMode::MathOnly);
        }));
    let mathml_editor = probe.clone();
    let undo_editor = probe.clone();
    let redo_editor = probe.clone();
    let save_editor = probe.clone();
    let row3 = view()
        .flex_row()
        .gap(px(6.0))
        .child(action("Probe set mathml", move || {
            let _ = rich_edit_set_mathml(&mathml_editor, PROBE_MATHML);
        }))
        .child(action("Probe undo", move || {
            rich_edit_undo(&undo_editor);
        }))
        .child(action("Probe redo", move || {
            rich_edit_redo(&redo_editor);
        }))
        .child(action("Probe save", move || {
            saved.set(rich_edit_save_document_text(&save_editor));
        }));
    let restore_editor = probe.clone();
    let lock_on = locked;
    let lock_off = locked;
    let disable_on = disabled;
    let disable_off = disabled;
    let row4 = view()
        .flex_row()
        .gap(px(6.0))
        .child(action("Probe restore", move || {
            let _ = rich_edit_restore_document_text(&restore_editor, &saved.get());
        }))
        .child(action("Probe readonly", move || lock_on.set(true)))
        .child(action("Probe editable", move || lock_off.set(false)))
        .child(action("Probe disable", move || disable_on.set(true)))
        .child(action("Probe enable", move || disable_off.set(false)));
    let command = |label: &'static str, command: MathCommand| -> AnyElement {
        let editor = probe.clone();
        action(label, move || {
            rich_edit_math_command(&editor, command);
        })
        .into_element()
    };
    let row5 = view()
        .flex_row()
        .gap(px(6.0))
        .child(command(
            "Probe cmd fraction",
            MathCommand::Structure(StructureKind::Fraction),
        ))
        .child(command(
            "Probe cmd root",
            MathCommand::Structure(StructureKind::SquareRoot),
        ))
        .child(command(
            "Probe cmd sup",
            MathCommand::Wrap(WrapKind::Superscript),
        ))
        .child(command(
            "Probe cmd matrix",
            MathCommand::Structure(StructureKind::Matrix {
                rows: 2,
                columns: 2,
            }),
        ))
        .child(command("Probe add row", MathCommand::AddMatrixRow))
        .child(command("Probe add column", MathCommand::AddMatrixColumn))
        .child(command("Probe delete row", MathCommand::DeleteMatrixRow))
        .child(command(
            "Probe delete column",
            MathCommand::DeleteMatrixColumn,
        ))
        .child(command("Probe release", MathCommand::ReleaseStructure));

    let mode_probe = probe.clone();
    let mode_line = status_text(palette, move || {
        let _ = tick.get();
        format!(
            "probe mode: {}",
            mode_text(rich_edit_math_mode(&mode_probe))
        )
    });
    let caret_probe = probe.clone();
    let caret_line = status_text(palette, move || {
        let _ = tick.get();
        if let Some(wake) = wake {
            let _ = wake.get();
        }

        probe_caret_text(&caret_probe)
    });
    let latex_probe = probe.clone();
    let latex_line = status_text(palette, move || {
        let _ = tick.get();
        let text =
            rich_edit_get_latex(&latex_probe).unwrap_or_else(|error| format!("error {error:?}"));
        format!("probe latex: {text}")
    });
    let input_probe = probe.clone();
    let input_line = status_text(palette, move || {
        let _ = tick.get();
        format!("probe input: {}", probe_input_text(&input_probe))
    });
    let plain_probe = probe.clone();
    let plain_line = status_text(palette, move || {
        let _ = tick.get();
        format!("probe plain: {}", rich_edit_plain_text(&plain_probe))
    });
    let geom_probe = probe.clone();
    let geom_line = status_text(palette, move || {
        let _ = tick.get();
        if let Some(wake) = wake {
            let _ = wake.get();
        }

        probe_geometry_text(&geom_probe)
    });
    let flags_line = status_text(palette, move || {
        let _ = tick.get();
        format!(
            "probe flags: readonly={} disabled={} saved={} calls={}",
            locked.get(),
            disabled.get(),
            saved.get().len(),
            tick.get()
        )
    });
    specimen(
        view()
            .w_full()
            .flex_col()
            .gap(px(8.0))
            .child(editor)
            .child(row1)
            .child(row2)
            .child(row3)
            .child(row4)
            .child(row5)
            .child(latex_line)
            .child(input_line)
            .child(plain_line)
            .child(caret_line)
            .child(mode_line)
            .child(geom_line)
            .child(flags_line),
    )
    .into_element()
}

#[component]
fn RichEditMathEditorSpecimen() -> impl IntoElement {
    let (theme, appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "RichEditBox math editor",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            if std::env::args().any(|arg| arg == "--probe") {
                return probe_page(palette).into_element();
            }
            let dark = computed(move || appearance.get() == Appearance::Dark);
            let theme_switch = fluent_nsh::controls::fluent_toggle_switch(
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
        FluentAppRoot::of::<RichEditMathEditorSpecimen>(),
        FluentAppOptions {
            title: "RichEditBox math editor".to_owned(),
            app_id: "dev.fluent.nsh.showcase.rich-edit-math-editor".to_owned(),
            size: (900, 1200),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
