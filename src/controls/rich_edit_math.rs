//! Math mode: whether a session reads what a person types as a formula.
//!
//! WinUI's `RichEditBox` has a math mode ([`RichEditMathMode`]). With it off,
//! the control is a normal rich text editor and a formula only appears through
//! an explicit insertion or a saved document. With it on, the control reads the
//! linear UnicodeMath encoding as a person types and converts a finished
//! expression into a formula node of the document.
//!
//! The mode is session state, not control state: it is one of the session's
//! plugins, so two views over one session agree, a rebuilt control keeps it, a
//! saved document restores it, and nothing is interpreted while it is off.
//!
//! # When a linear expression builds
//!
//! Typing every character into an atom would lock `1/2` at the `2` and never
//! let `1/23` reach the denominator, so a formula builds at a boundary instead:
//!
//! * typing a space after the expression (`1/2`, then a space)
//! * pasting a formula (linear text, TeX or MathML)
//! * the explicit setters ([`rich_edit_set_mathml`],
//!   [`rich_edit_set_unicode_math`])
//!
//! A paragraph break, a tab and moving the caret away do not build, so a line
//! that is not finished stays as the text it is. Anything that does not read as
//! a finished formula, `1/`, `x^`, `\fra` and `(a+b` included, is left alone:
//! the person keeps typing or backspaces over it, and nothing is lost.
//!
//! [`rich_edit_set_mathml`]: super::rich_edit_set_mathml
//! [`rich_edit_set_unicode_math`]: super::rich_edit_set_unicode_math

use std::sync::Arc;

use nsh_base::rich_editor::extensions::typography::{TypographyOptions, typography};
use nsh_base::rich_editor::extensions::{input_rules, starter};
use nsh_base::rich_editor::{
    extensions::close_history,
    formats::slice_to_text,
    model::Slice,
    state::{
        EditorState, EditorStateConfig, Plugin, PluginKey, PluginSpec, PluginState, TextSelection,
        Transaction, TransactionOrigin,
    },
};
use serde_json::{Value, json};

/// The starter kit's plugins for `schema`, with the typographic
/// substitutions that read as mathematics switched off.
///
/// The starter kit replaces typed `1/2 ` with `½`, `^2` with `²`, `*`
/// between numbers with `×`, `+/-` with `±` and `->` with `→`. WinUI's
/// `RichEditBox` does none of these, and they would take the characters
/// UnicodeMath input is made of before math mode ever sees them. The
/// other typographic rules (quotes, dashes, the ellipsis) stay.
pub(crate) fn starter_plugins(schema: &nsh_base::rich_editor::model::Schema) -> Vec<Plugin> {
    let mut plugins = starter::plugins(schema);
    let mut options = TypographyOptions::default();
    options.one_half = None;
    options.one_quarter = None;
    options.three_quarters = None;
    options.superscript_two = None;
    options.superscript_three = None;
    options.multiplication = None;
    options.plus_minus = None;
    options.not_equal = None;
    options.left_arrow = None;
    options.right_arrow = None;
    let mut rules = typography(&options);
    rules.extend(starter::type_rules(schema));
    let input = input_rules::input_rules(rules);
    // Plugin keys carry a per-instance suffix (`inputRules$0`), so the
    // kinds are compared without it.
    let input_key = input.key();
    let kind = input_key
        .name()
        .split('$')
        .next()
        .unwrap_or_default()
        .to_owned();
    if let Some(first) = plugins.first_mut()
        && first.key().name().split('$').next() == Some(kind.as_str())
    {
        *first = input;
    }
    plugins
}

use crate::math::{
    MathDisplayMode, MathError, MathExpression, MathInputSyntax, MathNode, ast_from_latex,
    ast_from_unicode_math, expression_of, is_math_node, math_node, read_math_input,
    unicode_math_from_ast,
};

/// The key the session's math mode is kept under.
pub(crate) const MATH_MODE_KEY: &str = "fluent-rich-edit-box-math-mode";

/// Whether a session reads rich text, or the formulas in it.
///
/// WinUI has the same two states (`RichEditMathMode.NoMath` and `MathOnly`).
/// The default is [`NoMath`](RichEditMathMode::NoMath): a session is a rich
/// text editor until it is told otherwise, and a saved document that does not
/// name a mode opens as one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RichEditMathMode {
    /// Rich text: formulas are nodes in the document, and typing is never
    /// interpreted as math.
    #[default]
    NoMath,
    /// Math: linear UnicodeMath is read as a person types it, and the
    /// document holds formulas.
    MathOnly,
}

impl RichEditMathMode {
    /// The stable name used in saved documents (`"nomath"`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoMath => "nomath",
            Self::MathOnly => "mathonly",
        }
    }

    /// The mode named `name`, if this version knows it.
    pub fn parse_name(name: &str) -> Option<Self> {
        match name
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_'], "")
            .as_str()
        {
            "nomath" | "off" | "none" | "text" => Some(Self::NoMath),
            "mathonly" | "on" | "math" => Some(Self::MathOnly),
            _ => None,
        }
    }

    /// Whether the session reads formulas from what is typed.
    pub fn is_math(self) -> bool {
        self == Self::MathOnly
    }
}

/// The plugin: the mode itself, and the linear input that builds formulas.
#[derive(Debug)]
struct MathModePlugin {
    key: PluginKey,
    mode: RichEditMathMode,
}

/// The mode as plugin state, so it follows the session and its saved form.
#[derive(Debug, Clone, Copy)]
struct MathModeState {
    mode: RichEditMathMode,
}

/// The plugin holding `mode`.
pub(crate) fn math_mode_plugin(mode: RichEditMathMode) -> Plugin {
    Arc::new(MathModePlugin {
        key: PluginKey::new(MATH_MODE_KEY),
        mode,
    })
}

/// The session's math mode; a session with no such plugin is rich text.
pub(crate) fn math_mode_of(state: &EditorState) -> RichEditMathMode {
    math_mode_state(state).unwrap_or_default()
}

fn math_mode_state(state: &EditorState) -> Option<RichEditMathMode> {
    PluginKey::new(MATH_MODE_KEY)
        .get_state::<MathModeState>(state)
        .map(|state| state.mode)
}

/// `plugins` with the math mode plugin set to `mode` (added when missing).
pub(crate) fn with_math_mode(plugins: &[Plugin], mode: RichEditMathMode) -> Vec<Plugin> {
    let mut found = false;
    let mut next: Vec<Plugin> = plugins
        .iter()
        .map(|plugin| {
            if plugin.key().name() == MATH_MODE_KEY {
                found = true;
                math_mode_plugin(mode)
            } else {
                plugin.clone()
            }
        })
        .collect();
    if !found {
        next.push(math_mode_plugin(mode));
    }
    next
}

impl PluginSpec for MathModePlugin {
    fn key(&self) -> PluginKey {
        self.key.clone()
    }

    fn init_state(&self, _config: &EditorStateConfig, _state: &EditorState) -> Option<PluginState> {
        Some(Arc::new(MathModeState { mode: self.mode }))
    }

    fn state_to_json(&self, value: &PluginState) -> Option<Value> {
        let state = value.downcast_ref::<MathModeState>()?;
        Some(json!({ "mode": state.mode.as_str() }))
    }

    fn state_from_json(
        &self,
        _config: &EditorStateConfig,
        json: &Value,
        _state: &EditorState,
    ) -> Option<PluginState> {
        let mode = json
            .get("mode")
            .and_then(Value::as_str)
            .and_then(RichEditMathMode::parse_name)
            .unwrap_or(self.mode);
        Some(Arc::new(MathModeState { mode }))
    }

    /// The linear expression that ends at the typing, when one just finished,
    /// and the formula a person starts typing over.
    fn handle_text_input(
        &self,
        state: &EditorState,
        from: usize,
        to: usize,
        text: &str,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        // The live state, not the plugin's construction mode: a document
        // restored into a session of another mode carries its own mode.
        if !math_mode_of(state).is_math() {
            return false;
        }
        if from != to {
            return edit_formula(state, from, to, text, dispatch);
        }
        if text != " " {
            return false;
        }
        build_linear(state, from, text, dispatch)
    }

    /// A pasted formula becomes the formula, instead of a line of syntax.
    fn handle_paste(
        &self,
        state: &EditorState,
        slice: &Slice,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        if !math_mode_of(state).is_math() {
            return false;
        }
        let Some(expression) = pasted_formula(slice) else {
            return false;
        };
        let Some(node) = math_node(state.schema(), &expression) else {
            return false;
        };
        let selection = state.selection();
        let (from, to) = (selection.from(), selection.to());
        let mut tr = state.tr();
        if tr.replace_range_with(from, to, node).is_err() {
            return false;
        }
        tr.set_selection(TextSelection::create(tr.doc(), from + 1, None));
        tr.set_origin(TransactionOrigin::Input);
        tr.scroll_into_view();
        close_history(&mut tr);
        dispatch(tr);
        true
    }
}

/// The formula a paste carries: one line of linear math, TeX or MathML.
fn pasted_formula(slice: &Slice) -> Option<MathExpression> {
    let text = slice_to_text(slice).trim().to_owned();
    if text.is_empty() || text.contains('\n') {
        return None;
    }
    let syntax = if text.starts_with('<') {
        MathInputSyntax::MathMl
    } else {
        MathInputSyntax::UnicodeMath
    };
    let input = read_math_input(&text, syntax).ok()?;
    if !builds_to_formula(&input.ast) {
        return None;
    }
    // A pasted formula joins the line it is pasted into, so a document that
    // says `display="block"` is still set as a formula in the flow.
    Some(MathExpression::new(input.latex).display_mode(MathDisplayMode::Inline))
}

/// Replaces the linear expression that ends at `at` with the formula it means,
/// followed by the typed boundary text.
fn build_linear(
    state: &EditorState,
    at: usize,
    typed: &str,
    dispatch: &mut dyn FnMut(Transaction),
) -> bool {
    let Some((start, run)) = linear_run_before(state, at) else {
        return false;
    };
    let Ok(ast) = ast_from_unicode_math(&run) else {
        return false;
    };
    if !builds_to_formula(&ast) {
        return false;
    }
    // The node keeps the characters that were typed, with their syntax: the
    // document then holds the original input, not only its meaning.
    let expression = MathExpression::unicode_math(run);
    if expression.resolved().is_err() {
        return false;
    }
    let Some(node) = math_node(state.schema(), &expression) else {
        return false;
    };
    let mut tr = state.tr();
    if tr.replace_range_with(start, at, node).is_err() {
        return false;
    }
    let after = start + 1;
    if !typed.is_empty() {
        tr.insert_text(typed, Some(after), None);
    }
    let caret = (after + utf16_len(typed)).min(tr.doc().content().size());
    tr.set_selection(TextSelection::create(tr.doc(), caret, None));
    tr.set_origin(TransactionOrigin::Input);
    tr.scroll_into_view();
    // The conversion is its own undo step: undoing it brings back the linear
    // expression, and undoing again removes what was typed before it. An
    // appended transaction would merge the two and lose that step.
    close_history(&mut tr);
    dispatch(tr);
    true
}

/// Typing over a whole formula turns it back into the linear text it came
/// from, with the typed character after it, so a built formula can be edited.
fn edit_formula(
    state: &EditorState,
    from: usize,
    to: usize,
    text: &str,
    dispatch: &mut dyn FnMut(Transaction),
) -> bool {
    if text.is_empty() || text.contains('\n') {
        return false;
    }
    if !text.chars().any(|character| !character.is_whitespace()) {
        return false;
    }
    let Some(node) = state.doc().node_at(from) else {
        return false;
    };
    if !is_math_node(&node) || to != from + node.node_size() {
        return false;
    }
    let Some(expression) = expression_of(&node) else {
        return false;
    };
    let Ok(linear) = linear_source(&expression) else {
        return false;
    };
    let typed = format!("{linear}{text}");
    // A block formula becomes a paragraph of its own, so the text starts one
    // position after the node; an inline formula becomes text in place.
    let opening = if node.is_inline() { 0 } else { 1 };
    let mut tr = state.tr();
    tr.insert_text(&typed, Some(from), Some(to));
    let caret = (from + opening + utf16_len(&typed)).min(tr.doc().content().size());
    tr.set_selection(TextSelection::create(tr.doc(), caret, None));
    tr.set_origin(TransactionOrigin::Input);
    tr.scroll_into_view();
    dispatch(tr);
    true
}

/// The characters between the start of the text block and `at` that are linear
/// math, with the position they start at.
fn linear_run_before(state: &EditorState, at: usize) -> Option<(usize, String)> {
    let resolved = state.doc().resolve(at).ok()?;
    let parent = resolved.parent();
    if !parent.is_textblock() || parent.ty().spec().code {
        return None;
    }
    let before = parent
        .content()
        .text_between(0, resolved.parent_offset, None, Some("\u{fffc}"));
    let mut run = String::new();
    let mut width = 0;
    for character in before.chars().rev() {
        if !is_linear_character(character) {
            break;
        }
        width += character.len_utf16();
        run.insert(0, character);
    }
    if run.is_empty() || width > at {
        return None;
    }
    Some((at - width, run))
}

/// Whether `character` can be part of a linear formula.
fn is_linear_character(character: char) -> bool {
    if character.is_whitespace() || character.is_control() {
        return false;
    }
    if character.is_ascii() {
        return matches!(
            character,
            '0'..='9'
                | 'A'..='Z'
                | 'a'..='z'
                | '+'
                | '-'
                | '*'
                | '/'
                | '^'
                | '_'
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '.'
                | ','
                | '!'
                | '\''
                | '&'
                | '|'
                | '<'
                | '>'
                | '='
                | ':'
                | ';'
                | '\\'
        );
    }
    // The symbols UnicodeMath writes directly: Greek, operators, arrows, the
    // radical and the fences.
    !matches!(character, '\u{fffc}' | '\u{200b}')
}

/// Whether the structure is more than plain characters: a formula is built for
/// a fraction, a root, a script, a matrix and the like, not for `abc`.
fn builds_to_formula(node: &MathNode) -> bool {
    match node {
        MathNode::Fraction { .. }
        | MathNode::Sqrt(_)
        | MathNode::Root { .. }
        | MathNode::Scripts { .. }
        | MathNode::UnderOver { .. }
        | MathNode::Accent { .. }
        | MathNode::Delimited { .. }
        | MathNode::Matrix { .. }
        | MathNode::Style { .. } => true,
        MathNode::Row(children) => children.iter().any(builds_to_formula),
        _ => false,
    }
}

/// A formula's linear form, the text [`edit_formula`] puts back.
pub(crate) fn linear_source(expression: &MathExpression) -> Result<String, MathError> {
    let resolved = expression.resolved()?;
    let ast = ast_from_latex(resolved.source())?;
    unicode_math_from_ast(&ast)
}

/// Fails unless the session's math mode is on, as WinUI's math-only calls do.
pub(crate) fn require_math_mode(state: &EditorState) -> Result<(), MathError> {
    if math_mode_of(state).is_math() {
        Ok(())
    } else {
        Err(MathError::ModeOff)
    }
}

/// The formula the caret is in, next to, or the document's only one.
pub(crate) fn current_math(state: &EditorState) -> Option<MathExpression> {
    math_span(state)
        .and_then(|(at, _)| state.doc().node_at(at))
        .as_ref()
        .and_then(expression_of)
}

/// The span of the formula the caret is in, next to, or the document's only one.
pub(crate) fn math_span(state: &EditorState) -> Option<(usize, usize)> {
    let selection = state.selection();
    let (from, to) = (selection.from(), selection.to());
    if let Some(node) = state.doc().node_at(from)
        && is_math_node(&node)
        && to == from + node.node_size()
    {
        return Some((from, to));
    }
    // A non-empty selection that is not a formula is not a caret: what it
    // covers is about to be replaced, so a formula beside it must be left
    // alone instead of being read as the thing that was selected.
    if from != to {
        return None;
    }
    if let Some(at) = math_at(state, from) {
        return Some((at, at + 1));
    }
    only_math(state)
}

/// The position of the formula the caret sits right before or right after.
///
/// Being inside the same text block is not enough: a caret three characters
/// into the text after a formula must not be read as that formula, or an
/// insertion would replace the formula instead of inserting beside the caret.
fn math_at(state: &EditorState, at: usize) -> Option<usize> {
    let resolved = state.doc().resolve(at).ok()?;
    let parent = resolved.parent();
    if !parent.is_textblock() {
        return None;
    }
    let mut offset = resolved.start(resolved.depth);
    for candidate in 0..parent.child_count() {
        let child = parent.child(candidate);
        let size = child.node_size();
        if is_math_node(child) && (at == offset || at == offset + size) {
            return Some(offset);
        }
        offset += size;
    }
    None
}

/// The span of the document's one formula, when nothing else is in it.
fn only_math(state: &EditorState) -> Option<(usize, usize)> {
    let doc = state.doc();
    if doc.child_count() != 1 {
        return None;
    }
    let block = doc.child(0);
    if is_math_node(block) {
        return Some((0, block.node_size()));
    }
    if !block.is_textblock() {
        return None;
    }
    let mut found = None;
    let mut offset = 1;
    for index in 0..block.child_count() {
        let child = block.child(index);
        if is_math_node(child) {
            if found.is_some() {
                return None;
            }
            found = Some(offset);
        } else if !child.is_text() || !child.text().unwrap_or("").trim().is_empty() {
            return None;
        }
        offset += child.node_size();
    }
    found.map(|at| (at, at + 1))
}

/// A string's length in the UTF-16 code units document positions count.
fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}
