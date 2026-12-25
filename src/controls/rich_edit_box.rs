//! WinUI's `RichEditBox`: a multi-line rich text editor with a header,
//! placeholder, field chrome and rich formatting.
//!
//! The editing model is NSH's [`EditorSession`] over its ProseMirror-style
//! document. The session is the authority: edits, selection and formatting
//! commands update it directly, and `change` reports each new state. This is
//! deliberately different from `TextBox`'s scalar `Signal<String>`: rich
//! documents carry marks, blocks and a selection that a single string cannot
//! round-trip without losing the caret and undo history.
//!
//! The outer field follows WinUI's default `RichEditBox` template: a header,
//! 64 DIP minimum width, 32 DIP minimum height, 4 DIP corners, the shared
//! elevation/focus border and an invisible placeholder while the document is
//! empty. NSH supplies the editable surface, IME composition, selection,
//! clipboard, history, keyboard shortcuts and document model. See
//! `docs/controls/rich-edit-box.md` for the supported subset and deviations.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use nsh_base::rich_editor::{
    commands, extensions,
    formats::slice_to_text,
    model::{Node, Slice},
    state::{
        Decoration, DecorationSet, EditorState, EditorStateConfig, NodeSelection, Plugin,
        PluginKey, PluginSpec, TextSelection,
    },
    view::{
        EditorSession, NodeView, NodeViewCx, NodeViewEvent, NodeViews, PartStyles,
        RichEditorStyles, rich_editor,
    },
};
use nsh_base::text_view::PartStyle;
use nsh_core::element::{Style, StyleRefinement};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use super::rich_edit_math::{
    RichEditMathMode, current_math, linear_source, math_mode_of, math_mode_plugin, math_span,
    require_math_mode, with_math_mode,
};
use super::rich_edit_math_edit::{
    MathCommand, MathEditShared, ensure_math_edit, math_edit_shared, run_command,
};
use super::text_field::{
    FIELD_BORDER, FIELD_GROUP, FIELD_OUTER_RADIUS, FIELD_RADIUS, field_outline,
};
use crate::math::element as math_element;
use crate::math::{
    MATH_BLOCK_TYPE, MATH_INLINE_TYPE, MAX_EXPRESSION_LEN, MathDisplayMode, MathError,
    MathExpression, MathGeometry, MathInputSyntax, MathSelection, ast_from_latex, expression_of,
    is_math_node, math_node, math_schema, read_math_input, sanitized_size, write_math_input,
};
use crate::theme::{FluentTheme, Palette};

/// `TextControlThemeMinWidth`.
const MIN_WIDTH: f32 = 64.0;
/// `TextControlThemeMinHeight`.
const MIN_HEIGHT: f32 = 32.0;
/// `RichEditBoxTopHeaderMargin` bottom / the row gap in the template grid.
const HEADER_GAP: f32 = 8.0;
/// `TextControlThemePadding`: left 10, top 5, right 6, bottom 6.
const TEXT_LEFT: f32 = 10.0;
const TEXT_RIGHT: f32 = 6.0;
const TEXT_TOP: f32 = 5.0;
const TEXT_BOTTOM: f32 = 6.0;
/// `ControlContentThemeFontSize`.
const DEFAULT_FONT_SIZE: f32 = 14.0;

/// The WinUI `RichEditBox` properties that the Fluent wrapper exposes.
///
/// Every reactive setting is a [`Prop`], so it can be pinned or follow a
/// signal. The rich document itself lives in the [`EditorSession`] passed to
/// [`fluent_rich_edit_box`], not in these settings.
#[derive(Clone, Copy, Debug)]
pub struct RichEditBoxSettings {
    /// `PlaceholderText`: shown while the document has no visible content.
    pub placeholder: Prop<SharedString>,
    /// `IsReadOnly`: selectable and copyable, but user edits are refused.
    pub readonly: Prop<bool>,
    /// `IsEnabled=false`: no focus, pointer input or editing.
    pub disabled: Prop<bool>,
    /// `IsSpellCheckEnabled`; defaults on, as in WinUI. NSH maps this to
    /// automatic correction; it does not draw WinUI's spelling squiggles.
    pub spell_check: Prop<bool>,
    /// `SelectionHighlightColor`. `None` keeps the theme's focus accent.
    pub selection_color: Option<Prop<Hsla>>,
    /// `FontSize` in DIPs; defaults to 14.
    pub font_size: Prop<f32>,
    /// `FontFamily`; `None` keeps the inherited shell font.
    pub font_family: Option<Prop<SharedString>>,
    /// `CharacterSpacing` in 1/1000 em.
    pub character_spacing: Prop<f64>,
    /// `Foreground`; `None` uses the theme's primary text colour. As in the
    /// template it applies at rest; hover and focus use the theme text fill.
    pub foreground: Option<Prop<AdaptiveColor>>,
    /// The field's minimum width; `TextControlThemeMinWidth` by default.
    pub min_width: Prop<f32>,
    /// The field's minimum height; `TextControlThemeMinHeight` by default.
    pub min_height: Prop<f32>,
}

impl Default for RichEditBoxSettings {
    fn default() -> Self {
        Self {
            placeholder: Prop::from(SharedString::default()),
            readonly: Prop::from(false),
            disabled: Prop::from(false),
            spell_check: Prop::from(true),
            selection_color: None,
            font_size: Prop::from(DEFAULT_FONT_SIZE),
            font_family: None,
            character_spacing: Prop::from(0.0_f64),
            foreground: None,
            min_width: Prop::from(MIN_WIDTH),
            min_height: Prop::from(MIN_HEIGHT),
        }
    }
}

impl RichEditBoxSettings {
    /// WinUI's defaults: no placeholder, editable, enabled, spell check on,
    /// 14 DIP regular text, at least 64 × 32 DIP.
    pub fn new() -> Self {
        Self::default()
    }

    /// `PlaceholderText`.
    pub fn placeholder(mut self, placeholder: impl Into<Prop<SharedString>>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// `IsReadOnly`.
    pub fn readonly(mut self, readonly: impl Into<Prop<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /// `IsEnabled=false`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// `IsSpellCheckEnabled`.
    pub fn spell_check(mut self, spell_check: impl Into<Prop<bool>>) -> Self {
        self.spell_check = spell_check.into();
        self
    }

    /// `SelectionHighlightColor`. NSH takes a concrete colour, not an
    /// adaptive pair.
    pub fn selection_color(mut self, color: impl Into<Prop<Hsla>>) -> Self {
        self.selection_color = Some(color.into());
        self
    }

    /// `FontSize`.
    pub fn font_size(mut self, font_size: impl Into<Prop<f32>>) -> Self {
        self.font_size = font_size.into();
        self
    }

    /// `FontFamily`.
    pub fn font_family(mut self, family: impl Into<Prop<SharedString>>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// `CharacterSpacing` in 1/1000 em.
    pub fn character_spacing(mut self, spacing: impl Into<Prop<f64>>) -> Self {
        self.character_spacing = spacing.into();
        self
    }

    /// `Foreground` at rest.
    pub fn foreground(mut self, foreground: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.foreground = Some(foreground.into());
        self
    }

    /// The field's minimum width.
    pub fn min_width(mut self, min_width: impl Into<Prop<f32>>) -> Self {
        self.min_width = min_width.into();
        self
    }

    /// The field's minimum height. A fixed height is given to the control
    /// from the outside with `.h(px(…))`; the editor scrolls inside it.
    /// `.h_full()` overrides a fixed `.h(…)` with the parent's height.
    pub fn min_height(mut self, min_height: impl Into<Prop<f32>>) -> Self {
        self.min_height = min_height.into();
        self
    }
}

/// The plugin key prefix of the selected-text ink decoration. The class is
/// part of the key, so a different selection colour replaces the plugin
/// instead of adding a second one.
const SELECTION_INK_PREFIX: &str = "fluent-rich-edit-box-selection-ink:";

/// Recolours the glyphs under the selection: NSH draws the highlight under the
/// text, so without this the selected text keeps the document's ink (black on
/// the light theme's blue highlight).
#[derive(Debug)]
struct SelectionInk {
    key: PluginKey,
    class: SharedString,
}

impl PluginSpec for SelectionInk {
    fn key(&self) -> PluginKey {
        self.key.clone()
    }

    fn decorations(&self, state: &EditorState) -> Option<DecorationSet> {
        let selection = state.selection();
        let (from, to) = (selection.from(), selection.to());
        if from >= to {
            return None;
        }
        let mut attrs = BTreeMap::new();
        attrs.insert("class".to_owned(), Value::from(self.class.as_ref()));
        Some(DecorationSet::create(
            state.doc(),
            vec![Decoration::inline(from, to, attrs)],
        ))
    }
}

/// The decoration class for selected text: white or black, whichever reads
/// better on each appearance's highlight. The Tailwind `dark:` variant makes
/// one class follow the appearance without reconfiguring the session.
fn selection_ink(p: Palette, settings: RichEditBoxSettings) -> String {
    let (light, dark) = match settings.selection_color {
        Some(color) => {
            let color = color.get();
            (color, color)
        }
        None => (p.focus.light, p.focus.dark),
    };
    let light = light.readable_text().to_hex();
    let dark = dark.readable_text().to_hex();
    if light == dark {
        format!("text-[{light}]")
    } else {
        format!("text-[{light}] dark:text-[{dark}]")
    }
}

/// Adds the selected-text ink plugin to `editor`, replacing an older class.
fn ensure_selection_ink(editor: &EditorSession, class: &str) {
    let key_name = format!("{SELECTION_INK_PREFIX}{class}");
    let state = editor.state();
    if state
        .plugins()
        .iter()
        .any(|plugin| plugin.key().name() == key_name)
    {
        return;
    }
    let mut plugins: Vec<Plugin> = state
        .plugins()
        .iter()
        .filter(|plugin| !plugin.key().name().starts_with(SELECTION_INK_PREFIX))
        .cloned()
        .collect();
    plugins.push(Arc::new(SelectionInk {
        key: PluginKey::new(&key_name),
        class: SharedString::from(class.to_owned()),
    }));
    if let Ok(state) = state.reconfigure(plugins) {
        editor.update_state(state);
    }
}

/// The alias used by the docs for NSH's session handle. It is cheap to clone
/// and shared by the editor view, formatting buttons and the caller.
pub type RichEditSession = EditorSession;

/// A new empty editable session over the starter schema plus the formula
/// node types, and the starter plugins.
///
/// The schema has paragraphs, headings, quotes, lists, code blocks, rules,
/// images, inline and block formulas, and the starter marks. The plugins give
/// the document input rules, Markdown paste, the base keymap and history. Use
/// [`EditorSession`]'s own API for commands, selection, HTML paste and
/// observation.
pub fn rich_edit_session() -> EditorSession {
    session_for_state(text_state(&math_schema(), ""))
}

/// A new starter session whose document is plain text split into paragraphs.
/// Every line, including an empty one, becomes a paragraph.
pub fn rich_edit_session_with_text(text: &str) -> EditorSession {
    let schema = math_schema();
    session_for_state(text_state(&schema, text))
}

fn session_for_state(state: EditorState) -> EditorSession {
    // No node views yet: a node view holds reactive props, which only exist
    // inside the runtime that builds the control. `fluent_rich_edit_box`
    // installs the formula views when it is built.
    EditorSession::new(state, NodeViews::new())
}

fn text_state(schema: &nsh_base::rich_editor::model::Schema, text: &str) -> EditorState {
    let doc = text_document(schema, text);
    let mut plugins = super::rich_edit_math::starter_plugins(schema);
    // Every session has a math mode, off by default, so a session that was
    // never told otherwise reports one and a saved document restores it.
    plugins.push(math_mode_plugin(RichEditMathMode::NoMath));
    EditorState::create(
        EditorStateConfig::new(schema.clone())
            .doc(doc)
            .plugins(plugins),
    )
    .expect("plain paragraphs are valid in the starter schema")
}

fn text_document(schema: &nsh_base::rich_editor::model::Schema, text: &str) -> Node {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let paragraphs: Vec<Value> = normalized
        .split('\n')
        .map(|line| {
            if line.is_empty() {
                json!({ "type": "paragraph" })
            } else {
                json!({
                    "type": "paragraph",
                    "content": [{ "type": "text", "text": line }]
                })
            }
        })
        .collect();
    let doc = json!({ "type": "doc", "content": paragraphs });
    schema
        .node_from_json(&doc)
        .expect("a JSON document of paragraphs and text is valid")
}

/// The document's plain text, with one newline between top-level blocks.
pub fn rich_edit_plain_text(editor: &EditorSession) -> String {
    let state = editor.state();
    let doc = state.doc();
    // The format writer, not `text_between`: a formula node's `render_text`
    // projects its source, which `text_between` does not consult.
    slice_to_text(&Slice::new(doc.content().clone(), 0, 0))
}

/// Replaces the document with plain text split into paragraphs, like
/// `ITextDocument.SetText(TextSetOptions.None, …)`.
///
/// Programmatic replacement resets the selection to the document start and
/// the undo history; use a transaction on [`EditorSession`] to keep either.
/// Marks, headings and other rich structure are intentionally replaced by
/// plain paragraphs.
pub fn rich_edit_set_text(editor: &EditorSession, text: &str) {
    let state = editor.state();
    let schema = state.schema().clone();
    let doc = text_document(&schema, text);
    let next = EditorState::create(
        EditorStateConfig::new(schema)
            .doc(doc)
            .plugins(state.plugins().to_vec()),
    )
    .expect("plain paragraphs are valid in the editor's schema");
    editor.update_state(next);
}

/// Selects `from..to` in document positions (UTF-16 code units for text).
/// Positions are clamped as NSH's text selection commands clamp them.
pub fn rich_edit_set_selection(editor: &EditorSession, from: u32, to: u32) {
    let state = editor.state();
    let mut tr = state.tr();
    tr.set_selection(TextSelection::create(
        state.doc(),
        from as usize,
        Some(to as usize),
    ));
    let _ = editor.dispatch(tr);
}

/// Toggles a starter mark on the current selection, or on the stored marks
/// for the next typed text when the selection is a caret. Returns whether
/// NSH applied the command. Known names include `bold`, `italic`,
/// `underline`, `strike`, `code`, `link` and `highlight`; a schema without
/// the mark returns `false`.
pub fn rich_edit_toggle_mark(editor: &EditorSession, mark: &str) -> bool {
    let state = editor.state();
    let Some(ty) = state.schema().mark_type(mark) else {
        return false;
    };
    let command = commands::toggle_mark(ty, None, true);
    editor.run(&command)
}

/// Whether `mark` applies to the current selection or stored marks, for a
/// formatting toolbar's pressed state. Unknown marks are inactive.
pub fn rich_edit_is_mark_active(editor: &EditorSession, mark: &str) -> bool {
    let state = editor.state();
    let Some(ty) = state.schema().mark_type(mark) else {
        return false;
    };
    commands::is_mark_active(&state, &ty)
}

/// A node view that draws a formula inside the editor.
///
/// It reads the source from the node's attributes, typesets it at the
/// editor's font size and paints it in the text colour. A selected formula
/// gets the selection colour and a readable ink, like selected text — unless
/// the caret is inside it: then the selection ink gives way to the caret and
/// the selection the formula itself carries.
struct MathNodeView {
    font_size: Prop<f32>,
    foreground: Option<Prop<AdaptiveColor>>,
    block: bool,
    edit: Arc<MathEditShared>,
}

impl MathNodeView {
    fn new(settings: RichEditBoxSettings, block: bool, edit: Arc<MathEditShared>) -> Self {
        Self {
            font_size: settings.font_size,
            foreground: settings.foreground,
            block,
            edit,
        }
    }
}

impl NodeView for MathNodeView {
    fn create(&self, cx: &NodeViewCx, _node: &Node) -> AnyElement {
        let palette = FluentTheme::current().palette();
        let font_size = self.font_size;
        let foreground = self.foreground;
        let block = self.block;
        let edit = self.edit.clone();
        let node = cx.node();
        let selected = cx.selected();
        let accent = palette.focus;
        let caret_ink = palette.ink;
        let selected_ink = AdaptiveColor {
            light: accent.light.readable_text(),
            dark: accent.dark.readable_text(),
        };
        edit.attach_session(&cx.session);
        edit.set_size(sanitized_size(font_size.get_untracked()));
        dynamic(move || {
            let current = node.get();
            let expression = expression_of(&current).unwrap_or_default();
            let size = sanitized_size(font_size.get());
            let is_selected = selected.get();
            // Where the caret stands in this formula, when it is in it. The
            // wake signal read here is what repaints the caret after a move.
            let _ = edit.wake_signal().get();
            let editing = edit
                .focus()
                .filter(|focus| focus.node.ptr_eq(&current))
                .map(|focus| focus.selection);
            let active = editing.is_some();
            let color = if is_selected && !active {
                Some(selected_ink)
            } else {
                foreground.map(|color| color.get())
            };
            // No padding: the box is the formula's own, so its middle stays
            // the math axis the node style aligns on.
            let mut formula = view().flex_none().relative().child(math_element::formula(
                &expression,
                size,
                color,
            ));
            if is_selected && !active {
                formula = formula
                    .bg(accent)
                    .rounded(px(2.0))
                    .outline(px(1.0))
                    .outline_color(accent);
            }
            if let Some(math_selection) = editing
                && let Ok(geometry) = MathGeometry::of(&expression, size)
            {
                let geometry = Rc::new(geometry);
                let shared = edit.clone();
                // A dynamic of its own: a blink or a caret move repaints this
                // layer only and never lays the formula out again.
                formula = formula.child(dynamic(move || {
                    let visible = shared.is_enabled()
                        && shared.is_focused()
                        && shared
                            .blink_signal()
                            .map(|blink| blink.get())
                            .unwrap_or(true);

                    caret_layer(&geometry, &math_selection, caret_ink, accent, visible)
                }));
            }
            if block {
                view()
                    .flex()
                    .flex_row()
                    .w_full()
                    .justify_center()
                    .py(px(4.0))
                    .child(formula)
                    .into_element()
            } else {
                formula.align_middle().into_element()
            }
        })
    }

    /// A press on a formula is hit tested against its real layout. When the
    /// formula is not selected yet, the point waits for the node selection
    /// transaction the editor makes. When it already is, no transaction is
    /// coming, so the caret is attached here and the press is handled:
    /// otherwise a second press after undo, or on a selected formula, would
    /// do nothing.
    fn handle_event(&self, event: &NodeViewEvent) -> bool {
        if let NodeViewEvent::Press { at, click } = event
            && !click.read_only
        {
            return self.edit.note_press(at.x.0, at.y.0);
        }
        false
    }
}

/// The selection and caret drawn over a formula while its structure is being
/// edited, in the formula box's own points.
fn caret_layer(
    geometry: &MathGeometry,
    selection: &MathSelection,
    ink: AdaptiveColor,
    accent: AdaptiveColor,
    visible: bool,
) -> AnyElement {
    let mut layer = view()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .w(px(geometry.width() as f32))
        .h(px(geometry.height() as f32));
    let collapsed = selection.anchor == selection.head;
    if !collapsed {
        for rect in geometry.selection_rects(&selection.anchor, &selection.head) {
            layer = layer.child(
                view()
                    .absolute()
                    .left(px(rect.x as f32))
                    .top(px(rect.y as f32))
                    .w(px((rect.width as f32).max(1.0)))
                    .h(px(rect.height as f32))
                    .bg(accent)
                    .opacity(0.35)
                    .into_element(),
            );
        }
    }
    if visible
        && collapsed
        && let Some(rect) = geometry.caret_rect(&selection.head)
    {
        layer = layer.child(
            view()
                .absolute()
                .left(px(rect.x as f32))
                .top(px(rect.y as f32))
                .w(px((rect.width as f32).max(1.0)))
                .h(px(rect.height as f32))
                .bg(ink)
                .into_element(),
        );
    }
    layer.into_element()
}

/// Gives `editor` the formula node views when it has none, so a formula in
/// its document is drawn rather than left as an empty atom.
///
/// A session made by [`rich_edit_session`] already has them at the default
/// size; the control passes its own settings. The first settings a session is
/// given win, so two controls sharing one session draw at one font size.
fn install_math_node_views(
    editor: &EditorSession,
    settings: RichEditBoxSettings,
    edit: Arc<MathEditShared>,
) {
    let mut views = editor.node_views();
    let mut changed = false;
    if views.get(MATH_INLINE_TYPE).is_none() {
        views.insert(
            MATH_INLINE_TYPE,
            Arc::new(MathNodeView::new(settings, false, edit.clone())),
        );
        changed = true;
    }
    if views.get(MATH_BLOCK_TYPE).is_none() {
        views.insert(
            MATH_BLOCK_TYPE,
            Arc::new(MathNodeView::new(settings, true, edit)),
        );
        changed = true;
    }
    if changed {
        editor.set_node_views(views);
    }
}

/// Inserts `expression` at the caret, or over the selection, as one document
/// node: in the flow of the paragraph, or as a block of its own.
///
/// The insertion is an ordinary transaction, so it is one undo step, it fires
/// the session's listeners, and it leaves the caret after the formula. The
/// expression's [`MathDisplayMode`] picks the node type. Returns whether the
/// schema has formula nodes and NSH applied the transaction.
pub fn rich_edit_insert_math(editor: &EditorSession, expression: &MathExpression) -> bool {
    let state = editor.state();
    let Some(node) = math_node(state.schema(), expression) else {
        return false;
    };
    let mut tr = state.tr();
    state.selection().replace_with(&mut tr, node);
    tr.scroll_into_view();
    nsh_base::rich_editor::extensions::close_history(&mut tr);
    editor.dispatch(tr).is_ok()
}

/// Inserts `expression` as a display formula on a block of its own, whatever
/// its mode says.
pub fn rich_edit_insert_math_block(editor: &EditorSession, expression: &MathExpression) -> bool {
    let block = expression.clone().display_mode(MathDisplayMode::Block);
    rich_edit_insert_math(editor, &block)
}

/// Inserts a formula written in `syntax` at the caret, or over the selection,
/// converting it to the TeX a document stores. The source's own display mode
/// picks the node type (a `display="block"` MathML document becomes a block).
pub fn rich_edit_insert_math_input(
    editor: &EditorSession,
    source: &str,
    syntax: MathInputSyntax,
) -> Result<bool, MathError> {
    let input = read_math_input(source, syntax)?;
    let expression = MathExpression::new(input.latex).display_mode(input.display);
    check_layout(&expression)?;
    Ok(rich_edit_insert_math(editor, &expression))
}

/// Replaces the selected formula's source with one written in `syntax`.
pub fn rich_edit_replace_math_input(
    editor: &EditorSession,
    source: &str,
    syntax: MathInputSyntax,
) -> Result<bool, MathError> {
    let input = read_math_input(source, syntax)?;
    let expression = MathExpression::new(input.latex).display_mode(input.display);
    check_layout(&expression)?;
    Ok(rich_edit_replace_math(editor, &expression))
}

/// The selected formula written in `syntax`, or `None` when the selection is
/// not exactly one formula (or the formula does not fit that syntax).
pub fn rich_edit_math_in_syntax(editor: &EditorSession, syntax: MathInputSyntax) -> Option<String> {
    let expression = rich_edit_selected_math(editor)?;
    let resolved = expression.resolved().ok()?;
    let ast = ast_from_latex(resolved.source()).ok()?;
    write_math_input(&ast, syntax, expression.mode()).ok()
}

/// The selected formula as MathML 3, the form WinUI's `GetMathML` returns.
pub fn rich_edit_math_mathml(editor: &EditorSession) -> Option<String> {
    rich_edit_math_in_syntax(editor, MathInputSyntax::MathMl)
}

/// The selected formula as the linear text WinUI's math mode accepts.
pub fn rich_edit_math_linear(editor: &EditorSession) -> Option<String> {
    rich_edit_math_in_syntax(editor, MathInputSyntax::UnicodeMath)
}

/// The session's math mode: [`RichEditMathMode::NoMath`] until
/// [`rich_edit_set_math_mode`] turns it on.
///
/// The mode is the session's, not the control's: every view over the session
/// agrees, and a saved document restores it.
pub fn rich_edit_math_mode(editor: &EditorSession) -> RichEditMathMode {
    math_mode_of(&editor.state())
}

/// Sets the session's math mode, as `ITextDocument.SetMathMode` does.
///
/// A real switch starts a new, empty document: the content, the undo and redo
/// history and the selection go, because the document a math editor holds and
/// the one a rich text editor holds are not the same document. Setting the
/// mode that is already set changes nothing, so a re-render, a theme change or
/// a restored document cannot empty the editor.
///
/// Returns whether the mode changed.
pub fn rich_edit_set_math_mode(editor: &EditorSession, mode: RichEditMathMode) -> bool {
    let state = editor.state();
    if math_mode_of(&state) == mode {
        return false;
    }
    let schema = state.schema().clone();
    let plugins = with_math_mode(state.plugins(), mode);
    let doc = text_document(&schema, "");
    let Ok(next) = EditorState::create(EditorStateConfig::new(schema).doc(doc).plugins(plugins))
    else {
        return false;
    };
    editor.update_state(next);
    true
}

/// The current formula as MathML 3, the form WinUI's `GetMathML` returns.
///
/// The formula is the selected one, else the one the caret is inside or right
/// beside, else the document's only formula. A document that holds more than
/// that has no single current formula: the answer is the empty string, which
/// is what WinUI returns for a multi-line equation. Nothing about the document,
/// the selection, the focus or the history changes.
///
/// Fails with [`MathError::ModeOff`] while the session is not in math mode,
/// like WinUI's `E_INVALIDARG`.
pub fn rich_edit_get_mathml(editor: &EditorSession) -> Result<String, MathError> {
    let state = editor.state();
    require_math_mode(&state)?;
    let Some(expression) = current_math(&state) else {
        return Ok(String::new());
    };
    let resolved = expression.resolved()?;
    let ast = ast_from_latex(resolved.source())?;
    write_math_input(&ast, MathInputSyntax::MathMl, expression.mode())
}

/// Sets the current formula from MathML 3, as WinUI's `SetMathML` does.
///
/// The formula the caret is in, or the selected one, is replaced; with no
/// formula in the document it is inserted at the caret. Either way it is one
/// transaction, so it is one undo step and it is atomic: MathML this version
/// cannot read leaves the document, the selection and the history untouched
/// and returns the error, where WinUI clears the document on a malformed
/// string (see the deviation in `docs/controls/rich-edit-box.md`).
///
/// Fails with [`MathError::ModeOff`] while the session is not in math mode,
/// like WinUI's `E_INVALIDARG`; a rich text document is never rewritten by a
/// math-only call.
pub fn rich_edit_set_mathml(editor: &EditorSession, mathml: &str) -> Result<bool, MathError> {
    let state = editor.state();
    require_math_mode(&state)?;
    let input = read_math_input(mathml, MathInputSyntax::MathMl)?;
    let trimmed = mathml.trim();
    // A formula-sized document is kept as it was written, so the node holds
    // the original input and its format; a larger one is stored as the TeX it
    // reads as, which is what the typesetter reads anyway.
    let expression = if trimmed.len() <= MAX_EXPRESSION_LEN {
        MathExpression::mathml(trimmed.to_owned())
    } else {
        MathExpression::new(input.latex)
    }
    .display_mode(input.display);
    check_layout(&expression)?;
    Ok(set_current_math(editor, &expression))
}

/// Replaces the current formula with the linear UnicodeMath `source`.
///
/// This is this library's extension, not a WinUI call: the node keeps the
/// linear text that was given, so the document holds the input and not only
/// the formula it means. It works in both modes, because it is the explicit
/// setter; the automatic conversion is what math mode turns on.
pub fn rich_edit_set_unicode_math(editor: &EditorSession, source: &str) -> Result<bool, MathError> {
    let trimmed = source.trim();
    read_math_input(trimmed, MathInputSyntax::UnicodeMath)?;
    let expression = MathExpression::unicode_math(trimmed.to_owned());
    check_layout(&expression)?;
    Ok(set_current_math(editor, &expression))
}

/// The current formula's own input and syntax, exactly as stored in the document.
///
/// Unlike [`rich_edit_get_latex`], which answers the canonical TeX used for
/// typesetting, this keeps the original spelling: `a/b` in UnicodeMath stays
/// `a/b`, not `\frac{a}{b}`. It is the readout for a format control or a
/// persistence check, and it works while the formula's inner caret is active.
pub fn rich_edit_math_source(editor: &EditorSession) -> Option<(String, crate::math::MathSyntax)> {
    let state = editor.state();
    current_math(&state)
        .map(|expression| (expression.source().to_owned(), expression.math_syntax()))
}

/// The current formula as the canonical LaTeX used for typesetting.
///
/// An extension beside [`rich_edit_get_mathml`], for a conversion demo that
/// wants all three spellings of the same formula; the answer is the empty
/// string when the document has no single current formula.
pub fn rich_edit_get_latex(editor: &EditorSession) -> Result<String, MathError> {
    let state = editor.state();
    match current_math(&state) {
        Some(expression) => Ok(expression.resolved()?.source().to_owned()),
        None => Ok(String::new()),
    }
}

/// The current formula as linear UnicodeMath text, the form math mode reads.
///
/// An extension of this library beside [`rich_edit_get_mathml`]; the answer is
/// the empty string when the document has no single current formula.
pub fn rich_edit_get_unicode_math(editor: &EditorSession) -> Result<String, MathError> {
    let state = editor.state();
    match current_math(&state) {
        Some(expression) => linear_source(&expression),
        None => Ok(String::new()),
    }
}

/// Lays `expression` out once before a document change commits it.
///
/// A formula can parse and still not typeset: an unsupported construct, a
/// matrix over the layout's size limit, a colour the typesetter cannot read.
/// Inserting it would replace the reader's formula with the error fallback
/// text, so a setter that reads a foreign syntax refuses it instead and leaves
/// the document alone.
fn check_layout(expression: &MathExpression) -> Result<(), MathError> {
    crate::math::typeset(expression, expression.mode()).map(|_| ())
}

/// Replaces the current formula with `expression`, or inserts it when the
/// document has none. One transaction, so one undo step.
fn set_current_math(editor: &EditorSession, expression: &MathExpression) -> bool {
    let state = editor.state();
    match math_span(&state) {
        Some((from, to)) => replace_span_with_math(editor, from, to, expression),
        None => rich_edit_insert_math(editor, expression),
    }
}

/// The formula the selection covers, when it covers exactly one formula node.
///
/// A caret inside a paragraph returns nothing: a formula is selected whole, so
/// this is what a formatting toolbar checks and what
/// [`rich_edit_replace_math`] edits.
pub fn rich_edit_selected_math(editor: &EditorSession) -> Option<MathExpression> {
    let state = editor.state();
    let selection = state.selection();
    let from = selection.from();
    let to = selection.to();
    let node = state.doc().node_at(from)?;
    if !is_math_node(&node) || to != from + node.node_size() {
        return None;
    }
    expression_of(&node)
}

/// Whether the selection covers exactly one formula.
pub fn rich_edit_is_math_selected(editor: &EditorSession) -> bool {
    rich_edit_selected_math(editor).is_some()
}

/// Replaces the source of the selected formula, keeping the text around it.
/// Returns whether a formula was selected and the transaction applied.
///
/// An inline formula leaves the caret after it. A display formula is a block
/// of its own: turning an inline formula into one splits the paragraph it was
/// in, and turning a block formula into an inline one wraps it in a paragraph.
/// Both move the node, so the selection comes from the position the node has
/// in the new document, never from the one it had before the edit.
pub fn rich_edit_replace_math(editor: &EditorSession, expression: &MathExpression) -> bool {
    let state = editor.state();
    let selection = state.selection();
    let from = selection.from();
    let to = selection.to();
    let Some(current) = state.doc().node_at(from) else {
        return false;
    };
    if !is_math_node(&current) || to != from + current.node_size() {
        return false;
    }
    replace_span_with_math(editor, from, to, expression)
}

/// Replaces the formula occupying `from..to` with `expression`; the caller has
/// checked that the span is exactly one formula.
fn replace_span_with_math(
    editor: &EditorSession,
    from: usize,
    to: usize,
    expression: &MathExpression,
) -> bool {
    let state = editor.state();
    let Some(node) = math_node(state.schema(), expression) else {
        return false;
    };
    let inline = node.is_inline();
    let written = node.clone();
    let mut tr = state.tr();
    if tr.replace_range_with(from, to, node).is_err() {
        return false;
    }
    let (start, end) = (tr.mapping.map(from, -1), tr.mapping.map(to, 1));
    let Some(at) = formula_between(tr.doc(), start, end, &written) else {
        return false;
    };
    let next = if inline {
        TextSelection::create(tr.doc(), at + 1, None)
    } else {
        NodeSelection::create(tr.doc(), at)
    };
    tr.set_selection(next);
    tr.scroll_into_view();
    editor.dispatch(tr).is_ok()
}

/// The formula node carrying `written`'s markup that starts in `from..to`:
/// the region a replacement changed, which is where the node it wrote now
/// lives. A block replacement may split the paragraph, so the node is found
/// by what was written rather than by the position it had before the edit.
fn formula_between(doc: &Node, from: usize, to: usize, written: &Node) -> Option<usize> {
    let end = to.min(doc.content().size());
    if from > end {
        return None;
    }
    let mut found = None;
    doc.nodes_between(from, end, &mut |node, offset, _, _| {
        if node.same_markup(written) {
            found = Some(offset);
            return false;
        }
        true
    });
    found
}

/// Undoes the last document change through the session's history,
/// returning whether there was one. NSH's starter keymap binds `Ctrl+Z` to
/// the same command while the editor has focus.
pub fn rich_edit_undo(editor: &EditorSession) -> bool {
    editor.run(&(commands::command(extensions::undo) as commands::BoxCommand))
}

/// Redoes the last undone change, returning whether there was one (`Ctrl+Y`
/// and `Ctrl+Shift+Z` in the editor).
pub fn rich_edit_redo(editor: &EditorSession) -> bool {
    editor.run(&(commands::command(extensions::redo) as commands::BoxCommand))
}

/// The session's document, selection and plugin states as JSON: what
/// [`rich_edit_restore_document`] reads back.
pub fn rich_edit_save_document(editor: &EditorSession) -> Value {
    editor.state().to_json()
}

/// Replaces the session's document and selection with a saved one. Formula
/// nodes come back from their stored source, so nothing is lost to pixels.
/// Returns whether the value was a document this schema reads.
pub fn rich_edit_restore_document(editor: &EditorSession, document: &Value) -> bool {
    let state = editor.state();
    let config = EditorStateConfig::new(state.schema().clone()).plugins(state.plugins().to_vec());
    match EditorState::from_json(config, document) {
        Ok(next) => {
            editor.update_state(next);
            true
        }
        Err(_) => false,
    }
}

/// Deletes the current selection, returning whether there was one. A
/// selection that covers a formula deletes the whole formula.
pub fn rich_edit_delete_selection(editor: &EditorSession) -> bool {
    editor.run(&(commands::command(commands::delete_selection) as commands::BoxCommand))
}

/// [`rich_edit_save_document`] as JSON text, for a file or a settings store.
pub fn rich_edit_save_document_text(editor: &EditorSession) -> String {
    rich_edit_save_document(editor).to_string()
}

/// [`rich_edit_restore_document`] from the JSON text
/// [`rich_edit_save_document_text`] wrote. Returns whether it was a document
/// this schema reads.
pub fn rich_edit_restore_document_text(editor: &EditorSession, document: &str) -> bool {
    match serde_json::from_str::<Value>(document) {
        Ok(value) => rich_edit_restore_document(editor, &value),
        Err(_) => false,
    }
}

/// A WinUI `RichEditBox` over `editor`, with its Fluent field chrome.
///
/// `header` is the label above the field and the editor's accessible name
/// when non-empty. `editor` is the shared document and selection authority;
/// `change` runs after every document change (including programmatic ones
/// the NSH view observes) and can read the new state from the session.
///
/// The control fills its parent horizontally. Give it a fixed height from
/// the outside with `.h(px(200.0))` and the document scrolls within that box.
/// Do not follow it with `.h_full()`, which replaces the fixed height with
/// the parent's. Without a fixed height the field starts at `min_height` and
/// grows with its document.
pub fn fluent_rich_edit_box(
    header: impl Into<Prop<Option<SharedString>>>,
    editor: EditorSession,
    settings: RichEditBoxSettings,
    change: impl Fn(&EditorSession) + 'static,
) -> View {
    let theme = FluentTheme::current();
    let p = theme.palette;
    let header = header.into();
    let change = stored(Rc::new(change) as Rc<dyn Fn(&EditorSession)>);

    let focused = signal(false);
    let hovered = signal(false);
    let primary = editor.clone();
    // After the first frame, not during it: the plugin makes a new state, and
    // the view is told about states once it exists. The selection colour may be
    // a signal, so the class is kept in step.
    let ink_editor = editor.clone();
    effect(move || {
        let class = selection_ink(p, settings);
        ensure_selection_ink(&ink_editor, &class);
    });
    // Formulas need a node view to be drawn; the settings fix its size. The
    // session's structured-editing plugin keeps the caret inside a formula.
    let math_edit = ensure_math_edit(&editor, settings);
    install_math_node_views(&editor, settings, math_edit.clone());
    // One blink for the formula caret at the editor's own caret cadence; the
    // task ends with the component that started it.
    let blink = signal(true);
    drop(nsh_core::element::set_interval(
        std::time::Duration::from_millis(530),
        move || {
            let on = blink.get_untracked();
            let _ = blink.try_set(!on);
        },
    ));
    math_edit.set_blink(blink);
    // A read-only or disabled field keeps its formula but shows no caret.
    let enabled_edit = math_edit.clone();
    effect(move || {
        enabled_edit.set_enabled(!settings.readonly.get() && !settings.disabled.get());
    });
    let focus_edit = math_edit.clone();
    effect(move || {
        focus_edit.set_focused(focused.get());
    });

    let chrome = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .rounded(px(FIELD_OUTER_RADIUS))
        .bg(move || {
            if settings.disabled.get() {
                p.control_fill_disabled
            } else if focused.get() {
                p.surface
            } else {
                p.control_fill
            }
        })
        .group_hover_named(FIELD_GROUP, move |style| {
            style.bg(move || {
                if settings.disabled.get() {
                    p.control_fill_disabled
                } else if focused.get() {
                    p.surface
                } else {
                    p.control_fill_hover
                }
            })
        });

    let editor_view = rich_editor()
        .editor(editor.clone())
        .w_full()
        .flex_auto()
        .placeholder(move || Some(settings.placeholder.get()))
        .show_only_when_editable(false)
        .editable(move || !settings.readonly.get() && !settings.disabled.get())
        .auto_correct(move || settings.spell_check.get())
        .accessibility_label(move || {
            field_label(header.get().as_deref(), &settings.placeholder.get())
        })
        .focusable(move || !settings.disabled.get())
        .styles(move || editor_styles(p, settings, focused.get(), hovered.get()))
        .on_change(move |_: &_| (change.get())(&primary))
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false));

    let content = view()
        .w_full()
        .flex_auto()
        .flex_col()
        .pt(px(TEXT_TOP))
        .pb(px(TEXT_BOTTOM))
        .pl(px(TEXT_LEFT))
        .pr(px(TEXT_RIGHT))
        .disabled(move || settings.disabled.get())
        .child(editor_view);

    let field = view()
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .flex_auto()
        .min_h(move || px(non_negative(settings.min_height.get(), MIN_HEIGHT)))
        .p(px(FIELD_BORDER))
        .rounded(px(FIELD_RADIUS))
        .group_named(FIELD_GROUP)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .child(chrome)
        .child(content)
        .child(field_outline(p, focused, settings.disabled, || false));

    let header_element = when(
        move || header.get().is_some_and(|text| !text.is_empty()),
        move || {
            text(move || header.get().unwrap_or_default())
                .text_size(px(DEFAULT_FONT_SIZE))
                .line_height(px(20.0))
                .font_weight(FontWeight::NORMAL)
                .text_color(move || {
                    if settings.disabled.get() {
                        p.disabled_text
                    } else {
                        p.ink
                    }
                })
        },
    );

    view()
        .flex_col()
        .w_full()
        .min_w(move || px(non_negative(settings.min_width.get(), MIN_WIDTH)))
        .gap(px(HEADER_GAP))
        .child(header_element)
        .child(field)
}

fn field_label(header: Option<&str>, placeholder: &str) -> SharedString {
    match header {
        Some(header) if !header.is_empty() => header.to_owned().into(),
        _ => placeholder.to_owned().into(),
    }
}

fn non_negative(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        fallback
    }
}

fn font_size(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        DEFAULT_FONT_SIZE
    }
}

fn letter_spacing_dips(character_spacing: f64, size: f32) -> f32 {
    if character_spacing.is_finite() {
        (character_spacing / 1000.0 * f64::from(size)) as f32
    } else {
        0.0
    }
}

fn part_styles(entries: Vec<(&str, Style)>) -> PartStyles {
    PartStyles(
        entries
            .into_iter()
            .map(|(name, style)| (name.to_owned(), style))
            .collect::<BTreeMap<_, _>>(),
    )
}

fn style(refinement: StyleRefinement) -> Style {
    refinement.into()
}

/// Typography and palette for NSH's rich editor parts, mapped to WinUI's
/// text control tokens. Kept pure so the same map can be checked by tests.
fn editor_styles(
    p: Palette,
    settings: RichEditBoxSettings,
    focused: bool,
    hovered: bool,
) -> RichEditorStyles {
    let disabled = settings.disabled.get();
    let size = font_size(settings.font_size.get());
    let ink = if disabled {
        p.disabled_text
    } else if focused || hovered {
        p.ink
    } else {
        settings
            .foreground
            .map(|color| color.get())
            .unwrap_or(p.ink)
    };
    let spacing = letter_spacing_dips(settings.character_spacing.get(), size);
    let mut root = StyleRefinement::default()
        .text_size(px(size))
        .text_color(ink)
        .font_weight(FontWeight::NORMAL)
        .letter_spacing(AbsoluteLength::Points(px(spacing)));
    if let Some(family) = settings.font_family {
        root = root.font_family(family.get());
    }

    let selection = match settings.selection_color {
        Some(color) => {
            let hsla = color.get();
            AdaptiveColor {
                light: hsla,
                dark: hsla,
            }
        }
        None => p.focus,
    };
    let muted = if disabled { p.disabled_text } else { p.muted };
    let accent = if disabled { p.disabled_text } else { p.focus };
    let code = SharedString::from("Consolas");

    let heading = style(
        StyleRefinement::default()
            .font_weight(FontWeight::SEMIBOLD)
            .pt(px(4.0))
            .pb(px(2.0)),
    );
    let mut nodes: Vec<(&str, Style)> = vec![
        ("heading", heading),
        (
            "heading[level=1]",
            style(StyleRefinement::default().text_size(px((size * 2.0).max(28.0)))),
        ),
        (
            "heading[level=2]",
            style(StyleRefinement::default().text_size(px((size * 1.75).max(24.0)))),
        ),
        (
            "heading[level=3]",
            style(StyleRefinement::default().text_size(px((size * 1.45).max(20.0)))),
        ),
        (
            "heading[level=4]",
            style(StyleRefinement::default().text_size(px((size * 1.3).max(18.0)))),
        ),
        (
            "heading[level=5]",
            style(StyleRefinement::default().text_size(px((size * 1.15).max(16.0)))),
        ),
        (
            "heading[level=6]",
            style(StyleRefinement::default().text_size(px(size))),
        ),
        (
            "blockquote",
            style(StyleRefinement::default().text_color(muted)),
        ),
        (
            "codeBlock",
            style(
                StyleRefinement::default()
                    .font_family(code.clone())
                    .text_color(ink)
                    .bg(p.subtle_fill_hover)
                    .rounded(px(4.0))
                    .px(px(6.0))
                    .py(px(4.0)),
            ),
        ),
        (
            "bulletMarker",
            style(StyleRefinement::default().text_color(muted)),
        ),
        (
            "orderedMarker",
            style(StyleRefinement::default().text_color(muted)),
        ),
    ];
    nodes.push(("paragraph", style(StyleRefinement::default())));
    // A formula in a line stands on the math axis: `place` builds its box so
    // the axis is the box's middle, which is what `align-middle` puts on the
    // line's baseline. A block formula is centred by its own node view.
    nodes.push((
        MATH_INLINE_TYPE,
        style(StyleRefinement::default().align_middle()),
    ));
    nodes.push((MATH_BLOCK_TYPE, style(StyleRefinement::default())));

    let marks: Vec<(&str, Style)> = vec![
        (
            "bold",
            style(StyleRefinement::default().font_weight(FontWeight::BOLD)),
        ),
        ("italic", style(StyleRefinement::default().italic())),
        ("underline", style(StyleRefinement::default().underline())),
        ("strike", style(StyleRefinement::default().line_through())),
        (
            "code",
            style(
                StyleRefinement::default()
                    .font_family(code)
                    .text_color(accent)
                    .bg(p.subtle_fill_hover)
                    .rounded(px(3.0))
                    .px(px(3.0)),
            ),
        ),
        (
            "link",
            style(StyleRefinement::default().text_color(accent).underline()),
        ),
        (
            "highlight",
            style(StyleRefinement::default().bg(AdaptiveColor::rgb(0xfff3a3, 0x6b5a00))),
        ),
    ];

    let mut styles = RichEditorStyles::default();
    styles.root = Some(PartStyle(style(root)));
    styles.caret = Some(PartStyle(style(StyleRefinement::default().bg(ink))));
    // The highlight covers the glyphs' advance; a 1 DIP outline in the same
    // colour covers the side bearing of a trailing glyph (the last r of
    // "toolbar"): the rect alone stops short of its ink.
    styles.selection = Some(PartStyle(style(
        StyleRefinement::default()
            .bg(selection)
            .outline(px(1.0))
            .outline_color(selection),
    )));
    styles.placeholder = Some(PartStyle(style(
        StyleRefinement::default().text_color(muted),
    )));
    styles.nodes = Some(part_styles(nodes));
    styles.marks = Some(part_styles(marks));
    styles
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_base::rich_editor::extensions::starter;
    use nsh_base::rich_editor::state::{DecorationKind, Transaction, TransactionOrigin};
    use nsh_core::element::Runtime;

    fn with_runtime<T>(f: impl FnOnce() -> T) -> T {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        f()
    }

    #[test]
    fn defaults_match_the_winui_rich_edit_box() {
        with_runtime(|| {
            let settings = RichEditBoxSettings::new();
            assert_eq!(settings.placeholder.get_untracked(), "");
            assert!(!settings.readonly.get_untracked());
            assert!(!settings.disabled.get_untracked());
            assert!(settings.spell_check.get_untracked());
            assert_eq!(settings.font_size.get_untracked(), 14.0);
            assert_eq!(settings.min_width.get_untracked(), 64.0);
            assert_eq!(settings.min_height.get_untracked(), 32.0);
            assert_eq!(settings.character_spacing.get_untracked(), 0.0);
            assert!(settings.font_family.is_none());
            assert!(settings.selection_color.is_none());
            assert!(settings.foreground.is_none());
        });
    }

    #[test]
    fn builders_store_their_properties() {
        with_runtime(|| {
            let red = Hsla {
                h: 0.0,
                s: 1.0,
                l: 0.5,
                a: 1.0,
            };
            let settings = RichEditBoxSettings::new()
                .placeholder("Write")
                .readonly(true)
                .disabled(true)
                .spell_check(false)
                .selection_color(red)
                .font_size(24.0)
                .font_family("Arial")
                .character_spacing(100.0)
                .foreground(AdaptiveColor::rgb(0x5178be, 0x5178be))
                .min_width(320.0)
                .min_height(180.0);
            assert_eq!(settings.placeholder.get_untracked(), "Write");
            assert!(settings.readonly.get_untracked());
            assert!(settings.disabled.get_untracked());
            assert!(!settings.spell_check.get_untracked());
            assert!(settings.selection_color.is_some());
            assert_eq!(settings.font_size.get_untracked(), 24.0);
            assert_eq!(settings.font_family.unwrap().get_untracked(), "Arial");
            assert_eq!(settings.character_spacing.get_untracked(), 100.0);
            assert!(settings.foreground.is_some());
            assert_eq!(settings.min_width.get_untracked(), 320.0);
            assert_eq!(settings.min_height.get_untracked(), 180.0);
        });
    }

    #[test]
    fn sessions_start_empty_or_from_plain_paragraphs() {
        let empty = rich_edit_session();
        assert_eq!(rich_edit_plain_text(&empty), "");
        assert_eq!(empty.state().doc().child_count(), 1);
        let session = rich_edit_session_with_text("First\n\nThird");
        assert_eq!(session.state().doc().child_count(), 3);
        assert_eq!(rich_edit_plain_text(&session), "First\n\nThird");
    }

    #[test]
    fn set_text_replaces_the_document_with_plain_paragraphs() {
        let session = rich_edit_session_with_text("old text");
        rich_edit_set_text(&session, "new\r\nlines");
        assert_eq!(rich_edit_plain_text(&session), "new\nlines");
        assert_eq!(session.state().doc().child_count(), 2);
        rich_edit_set_text(&session, "");
        assert_eq!(rich_edit_plain_text(&session), "");
    }

    #[test]
    fn a_formula_is_inserted_in_the_flow_and_selected_whole() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("Area ");
            rich_edit_set_selection(&session, 6, 6);
            let expression = MathExpression::new("x^2");
            assert!(rich_edit_insert_math(&session, &expression));
            assert_eq!(rich_edit_plain_text(&session), "Area $x^2$");
            let at = first_math_position(&session).expect("the paragraph has a formula");
            let state = session.state();
            let node = state.doc().node_at(at).expect("a node starts there");
            rich_edit_set_selection(&session, at as u32, (at + node.node_size()) as u32);
            assert_eq!(
                rich_edit_selected_math(&session).map(|found| found.source().to_owned()),
                Some(String::from("x^2"))
            );
            assert!(rich_edit_is_math_selected(&session));
        });
    }

    #[test]
    fn a_selected_formula_can_be_replaced_and_deleted() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("");
            let expression = MathExpression::new("a+b");
            assert!(rich_edit_insert_math(&session, &expression));
            let at = first_math_position(&session).expect("the paragraph has a formula");
            select_math_at(&session, at);
            assert!(rich_edit_replace_math(
                &session,
                &MathExpression::new("c-d")
            ));
            assert_eq!(rich_edit_plain_text(&session), "$c-d$");
            let at = first_math_position(&session).expect("the replaced formula is there");
            select_math_at(&session, at);
            let state = session.state();
            let mut tr = state.tr();
            tr.delete_selection();
            assert!(session.dispatch(tr).is_ok());
            assert_eq!(rich_edit_plain_text(&session), "");
            assert!(first_math_position(&session).is_none());
        });
    }

    #[test]
    fn typing_after_a_block_formula_keeps_the_order() {
        with_runtime(|| {
            let session = math_session();
            rich_edit_set_selection(&session, 0, 0);
            assert!(rich_edit_insert_math_block(
                &session,
                &MathExpression::new("x")
            ));
            let at = first_math_position(&session).expect("a block formula");
            select_math_at(&session, at);
            type_text(&session, "a");
            type_text(&session, "b");
            // The block becomes a paragraph, so the text starts after its
            // opening position and each typed character lands after the last.
            assert_eq!(rich_edit_plain_text(&session).trim_end(), "xab");
        });
    }

    #[test]
    fn an_insert_far_from_a_formula_does_not_replace_it() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_insert_math(&session, &MathExpression::new("x")));
            rich_edit_set_selection(&session, 2, 2);
            type_text(&session, "abcdef");
            assert_eq!(rich_edit_plain_text(&session), "$x$abcdef");
            // Between the c and the d: beside the formula is not at it.
            rich_edit_set_selection(&session, 5, 5);
            assert!(rich_edit_set_unicode_math(&session, "y^2").expect("reads"));
            assert_eq!(rich_edit_plain_text(&session), "$x$abc$y^2$def");
        });
    }

    #[test]
    fn a_selected_text_range_is_replaced_instead_of_the_formula_beside_it() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_insert_math(&session, &MathExpression::new("x")));
            rich_edit_set_selection(&session, 2, 2);
            type_text(&session, "abcdef");
            assert_eq!(rich_edit_plain_text(&session), "$x$abcdef");
            // Selecting the text is not putting the caret there: what is
            // selected is replaced, and the formula before it stays.
            rich_edit_set_selection(&session, 2, 5);
            assert!(rich_edit_set_unicode_math(&session, "y^2").expect("reads"));
            assert_eq!(rich_edit_plain_text(&session), "$x$$y^2$def");
        });
    }

    #[test]
    fn an_insert_touching_a_formula_replaces_it() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_insert_math(&session, &MathExpression::new("x")));
            // The caret right after the formula is at the formula.
            rich_edit_set_selection(&session, 2, 2);
            assert!(rich_edit_set_unicode_math(&session, "y^2").expect("reads"));
            assert_eq!(rich_edit_plain_text(&session), "$y^2$");
        });
    }

    #[test]
    fn a_block_formula_gets_a_block_of_its_own_and_undoes() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("above");
            // A block formula cannot sit inside the paragraph, so put the caret
            // at the end of it: the insert point is then the position after it.
            rich_edit_set_selection(&session, 6, 6);
            let expression = MathExpression::new(r"\frac{a}{b}");
            assert!(rich_edit_insert_math_block(&session, &expression));
            let text = rich_edit_plain_text(&session);
            // The formula is a block between paragraphs, not text in a line.
            assert_eq!(text.trim_end(), "above\n$$\\frac{a}{b}$$", "{text}");
            assert_eq!(session.state().doc().child_count(), 3);
            let _ = &text;
            let undo = nsh_base::rich_editor::commands::command(|state, dispatch| {
                nsh_base::rich_editor::extensions::undo(state, dispatch)
            });
            assert!(session.run(&undo));
            assert_eq!(rich_edit_plain_text(&session), "above");
        });
    }

    #[test]
    fn a_document_with_formulas_saves_and_restores() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("before");
            assert!(rich_edit_insert_math(
                &session,
                &MathExpression::new("E = mc^2")
            ));
            let saved = rich_edit_save_document(&session);
            let restored = rich_edit_session();
            assert!(rich_edit_restore_document(&restored, &saved));
            assert_eq!(rich_edit_plain_text(&restored), "$E = mc^2$before");
            let at = first_math_position(&restored).expect("the formula came back");
            let node = restored
                .state()
                .doc()
                .node_at(at)
                .expect("a node starts there");
            assert_eq!(
                expression_of(&node).map(|found| found.source().to_owned()),
                Some(String::from("E = mc^2"))
            );
            assert!(!rich_edit_restore_document(&restored, &json!({"doc": 7})));
        });
    }

    #[test]
    fn a_broken_formula_stays_in_the_document_as_its_source() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("");
            let expression = MathExpression::new(r"\frac{a}");
            assert!(rich_edit_insert_math(&session, &expression));
            assert_eq!(rich_edit_plain_text(&session), "$\\frac{a}$");
            let at = first_math_position(&session).expect("it is still a node");
            let node = session
                .state()
                .doc()
                .node_at(at)
                .expect("a node starts there");
            assert_eq!(
                expression_of(&node).map(|found| found.source().to_owned()),
                Some(String::from(r"\frac{a}"))
            );
        });
    }

    #[test]
    fn a_session_without_formula_nodes_refuses_to_insert_one() {
        with_runtime(|| {
            let state = text_state(&starter::schema(), "");
            let session = EditorSession::new(state, NodeViews::new());
            assert!(!rich_edit_insert_math(&session, &MathExpression::new("x")));
            assert_eq!(rich_edit_plain_text(&session), "");
        });
    }

    #[test]
    fn typing_around_a_formula_keeps_it_and_keeps_selection_ink_working() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("");
            assert!(rich_edit_insert_math(&session, &MathExpression::new("y")));
            rich_edit_set_selection(&session, 1, 1);
            let state = session.state();
            let mut tr = state.tr();
            tr.insert_text("hi ", None, None);
            assert!(session.dispatch(tr).is_ok());
            assert_eq!(rich_edit_plain_text(&session), "hi $y$");
            let class = selection_ink(Palette::STANDARD, RichEditBoxSettings::new());
            ensure_selection_ink(&session, &class);
            assert_eq!(rich_edit_plain_text(&session), "hi $y$");
        });
    }

    fn first_math_position(session: &EditorSession) -> Option<usize> {
        let state = session.state();
        let doc = state.doc();
        let mut found = None;
        doc.nodes_between(0, doc.content().size(), &mut |node, offset, _, _| {
            if found.is_none() && is_math_node(node) {
                found = Some(offset);
                return false;
            }
            true
        });
        found
    }

    fn select_math_at(session: &EditorSession, at: usize) {
        let state = session.state();
        let node = state.doc().node_at(at).expect("a node starts there");
        rich_edit_set_selection(session, at as u32, (at + node.node_size()) as u32);
    }

    #[test]
    fn selection_ink_contrasts_with_the_highlight() {
        with_runtime(|| {
            assert_eq!(
                selection_ink(Palette::STANDARD, RichEditBoxSettings::new()),
                "text-[#FFFFFF] dark:text-[#000000]"
            );
            let green = Hsla {
                h: 1.0 / 3.0,
                s: 1.0,
                l: 0.25,
                a: 1.0,
            };
            let custom = RichEditBoxSettings::new().selection_color(green);
            assert_eq!(selection_ink(Palette::STANDARD, custom), "text-[#FFFFFF]");
        });
    }

    #[test]
    fn the_selection_ink_plugin_decorates_the_selected_range() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("hello world");
            let class = selection_ink(Palette::STANDARD, RichEditBoxSettings::new());
            ensure_selection_ink(&session, &class);
            let key = session
                .state()
                .plugins()
                .iter()
                .find(|plugin| plugin.key().name().starts_with(SELECTION_INK_PREFIX))
                .map(|plugin| plugin.key())
                .expect("the selection ink plugin is installed");
            // A caret has no glyphs to recolour.
            assert!(
                key.get(&session.state())
                    .expect("plugin")
                    .decorations(&session.state())
                    .is_none()
            );
            rich_edit_set_selection(&session, 1, 6);
            let decorations = key
                .get(&session.state())
                .expect("plugin")
                .decorations(&session.state())
                .expect("the selected range is decorated");
            let decoration = decorations.iter().next().expect("one decoration");
            assert_eq!((decoration.from, decoration.to), (1, 6));
            let DecorationKind::Inline { attrs, .. } = &decoration.kind else {
                panic!("the selection is decorated inline");
            };
            assert_eq!(
                attrs.get("class").and_then(Value::as_str),
                Some(class.as_str())
            );
        });
    }

    #[test]
    fn a_new_selection_ink_replaces_the_old_one() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("hello");
            let class = selection_ink(Palette::STANDARD, RichEditBoxSettings::new());
            ensure_selection_ink(&session, &class);
            let count = session.state().plugins().len();
            ensure_selection_ink(&session, &class);
            assert_eq!(session.state().plugins().len(), count);
            ensure_selection_ink(&session, "text-[#123456]");
            let state = session.state();
            let inks: Vec<_> = state
                .plugins()
                .iter()
                .filter(|plugin| plugin.key().name().starts_with(SELECTION_INK_PREFIX))
                .collect();
            assert_eq!(inks.len(), 1);
            assert_eq!(
                inks[0].key().name(),
                &format!("{SELECTION_INK_PREFIX}text-[#123456]")
            );
        });
    }

    #[test]
    fn selection_and_mark_commands_update_the_shared_session() {
        let session = rich_edit_session_with_text("hello world");
        // A paragraph starts at position 1; positions count UTF-16 units.
        rich_edit_set_selection(&session, 1, 6);
        assert_eq!(session.state().selection().from(), 1);
        assert_eq!(session.state().selection().to(), 6);
        assert!(rich_edit_toggle_mark(&session, "bold"));
        assert!(session.is_active(Some("bold"), None));
        assert!(!rich_edit_toggle_mark(&session, "notARichMark"));
        assert!(rich_edit_toggle_mark(&session, "bold"));
        assert!(!session.is_active(Some("bold"), None));
    }

    #[test]
    fn styling_map_contains_the_supported_rich_parts() {
        with_runtime(|| {
            let styles = editor_styles(Palette::STANDARD, RichEditBoxSettings::new(), false, false);
            let marks = styles.marks.expect("marks").0;
            for name in [
                "bold",
                "italic",
                "underline",
                "strike",
                "code",
                "link",
                "highlight",
            ] {
                assert!(marks.contains_key(name), "missing mark style: {name}");
            }
            let nodes = styles.nodes.expect("nodes").0;
            for name in [
                "paragraph",
                "heading",
                "heading[level=1]",
                "codeBlock",
                "blockquote",
            ] {
                assert!(nodes.contains_key(name), "missing node style: {name}");
            }
            assert!(styles.root.is_some());
            assert!(styles.caret.is_some());
            assert!(styles.selection.is_some());
            assert!(styles.placeholder.is_some());
        });
    }

    #[test]
    fn normalization_keeps_invalid_typography_safe() {
        assert_eq!(font_size(f32::NAN), DEFAULT_FONT_SIZE);
        assert_eq!(font_size(0.0), DEFAULT_FONT_SIZE);
        assert_eq!(font_size(24.0), 24.0);
        assert_eq!(letter_spacing_dips(f64::INFINITY, 14.0), 0.0);
        assert_eq!(letter_spacing_dips(100.0, 20.0), 2.0);
        assert_eq!(non_negative(-3.0, MIN_WIDTH), MIN_WIDTH);
        assert_eq!(non_negative(96.0, MIN_WIDTH), 96.0);
    }

    /// Inserts the inline formula `x` into `abc` and turns it into a display
    /// formula: the paragraph splits, so the node moves.
    fn split_abc_around_a_block_formula() -> EditorSession {
        let session = rich_edit_session_with_text("abc");
        rich_edit_set_selection(&session, 2, 2);
        assert!(rich_edit_insert_math(&session, &MathExpression::new("x")));
        let at = first_math_position(&session).expect("a formula is in the flow");
        select_math_at(&session, at);
        assert!(rich_edit_replace_math(
            &session,
            &MathExpression::new("y").display_mode(MathDisplayMode::Block)
        ));
        session
    }

    #[test]
    fn an_inline_formula_turned_into_a_block_formula_stays_selected() {
        with_runtime(|| {
            let session = split_abc_around_a_block_formula();
            // `a`, the display formula between the halves, then `bc`.
            assert_eq!(rich_edit_plain_text(&session), "a\n$$y$$\nbc");
            let state = session.state();
            assert_eq!(state.doc().child_count(), 3);
            let from = state.selection().from();
            let to = state.selection().to();
            let node = state.doc().node_at(from).expect("a node starts there");
            assert_eq!(node.ty().name(), MATH_BLOCK_TYPE);
            assert_eq!(to, from + node.node_size());
            assert_eq!(
                rich_edit_selected_math(&session).map(|found| found.source().to_owned()),
                Some(String::from("y"))
            );
        });
    }

    #[test]
    fn a_block_formula_never_selects_the_paragraph_before_it() {
        with_runtime(|| {
            // The formula starts the paragraph, so the split leaves it at
            // position 0 and the body paragraph right after it.
            let session = rich_edit_session_with_text("abc");
            rich_edit_set_selection(&session, 1, 1);
            assert!(rich_edit_insert_math(&session, &MathExpression::new("x")));
            let at = first_math_position(&session).expect("a formula is in the flow");
            select_math_at(&session, at);
            assert!(rich_edit_replace_math(
                &session,
                &MathExpression::new("y").display_mode(MathDisplayMode::Block)
            ));
            assert_eq!(rich_edit_plain_text(&session), "$$y$$\nabc");
            let state = session.state();
            let from = state.selection().from();
            let node = state.doc().node_at(from).expect("a node starts there");
            assert_eq!(node.ty().name(), MATH_BLOCK_TYPE);
            assert_eq!(from, 0);
            // Deleting the selection removes the formula, not the body text.
            let mut tr = session.state().tr();
            tr.delete_selection();
            assert!(session.dispatch(tr).is_ok());
            assert_eq!(rich_edit_plain_text(&session), "abc");
        });
    }

    #[test]
    fn a_block_formula_turned_into_an_inline_one_leaves_the_caret_after_it() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("abc");
            rich_edit_set_selection(&session, 4, 4);
            assert!(rich_edit_insert_math(
                &session,
                &MathExpression::new("x").display_mode(MathDisplayMode::Block)
            ));
            assert_eq!(rich_edit_plain_text(&session).trim_end(), "abc\n$$x$$");
            let at = first_math_position(&session).expect("a block formula is there");
            select_math_at(&session, at);
            assert!(rich_edit_replace_math(&session, &MathExpression::new("y")));
            assert_eq!(rich_edit_plain_text(&session).trim_end(), "abc\n$y$");
            let state = session.state();
            assert!(state.selection().empty());
            let at = first_math_position(&session).expect("the inline formula is there");
            let node = state.doc().node_at(at).expect("a node starts there");
            assert_eq!(node.ty().name(), MATH_INLINE_TYPE);
            assert_eq!(state.selection().from(), at + 1);
        });
    }

    #[test]
    fn a_cross_type_replacement_is_one_undo_step() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("abc");
            rich_edit_set_selection(&session, 2, 2);
            assert!(rich_edit_insert_math(&session, &MathExpression::new("x")));
            // End the insertion's event, so the undo below reaches the
            // replacement and nothing else.
            let mut close = session.state().tr();
            extensions::close_history(&mut close);
            assert!(session.dispatch(close).is_ok());
            let depth = extensions::undo_depth(&session.state());
            let at = first_math_position(&session).expect("a formula is in the flow");
            select_math_at(&session, at);
            assert!(rich_edit_replace_math(
                &session,
                &MathExpression::new("y").display_mode(MathDisplayMode::Block)
            ));
            assert_eq!(extensions::undo_depth(&session.state()), depth + 1);
            let undo = commands::command(|state, dispatch| extensions::undo(state, dispatch));
            assert!(session.run(&undo));
            assert_eq!(rich_edit_plain_text(&session), "a$x$bc");
            assert_eq!(session.state().doc().child_count(), 1);
        });
    }
    /// A session in math mode, the way the samples switch one on.
    fn math_session() -> EditorSession {
        let session = rich_edit_session();
        assert!(rich_edit_set_math_mode(
            &session,
            RichEditMathMode::MathOnly
        ));
        session
    }

    /// Types `text` the way the view does: every plugin's `handle_text_input`
    /// in order, then the view's own insertion when none handled it.
    fn type_text(session: &EditorSession, text: &str) {
        for character in text.chars() {
            let typed = character.to_string();
            let state = session.state();
            let selection = state.selection();
            let (from, to) = (selection.from(), selection.to());
            let mut transactions: Vec<Transaction> = Vec::new();
            let handled = {
                let mut dispatch = |tr: Transaction| transactions.push(tr);
                state
                    .plugins()
                    .iter()
                    .any(|plugin| plugin.handle_text_input(&state, from, to, &typed, &mut dispatch))
            };
            if !handled {
                let mut tr = state.tr();
                tr.insert_text(&typed, None, None);
                tr.set_origin(TransactionOrigin::Input);
                transactions.push(tr);
            }
            for tr in transactions {
                session
                    .dispatch(tr)
                    .expect("the editor applies what is typed");
            }
        }
    }

    fn saved_formula(session: &EditorSession) -> Option<MathExpression> {
        let at = first_math_position(session)?;
        let state = session.state();
        expression_of(&state.doc().node_at(at)?)
    }

    const A_FRACTION: &str = r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mi>a</mi><mi>b</mi></mfrac></math>"#;

    #[test]
    fn a_new_session_is_rich_text() {
        with_runtime(|| {
            let session = rich_edit_session();
            assert_eq!(rich_edit_math_mode(&session), RichEditMathMode::NoMath);
            assert_eq!(rich_edit_get_mathml(&session), Err(MathError::ModeOff));
            assert_eq!(
                rich_edit_set_mathml(&session, A_FRACTION),
                Err(MathError::ModeOff)
            );
            assert_eq!(rich_edit_plain_text(&session), "");
        });
    }

    #[test]
    fn the_modes_round_trip_and_keep_their_names() {
        for mode in [RichEditMathMode::NoMath, RichEditMathMode::MathOnly] {
            assert_eq!(RichEditMathMode::parse_name(mode.as_str()), Some(mode));
        }
        assert_eq!(RichEditMathMode::default(), RichEditMathMode::NoMath);
        assert!(!RichEditMathMode::NoMath.is_math());
        assert!(RichEditMathMode::MathOnly.is_math());
        assert_eq!(
            RichEditMathMode::parse_name("Math-Only"),
            Some(RichEditMathMode::MathOnly)
        );
        assert_eq!(RichEditMathMode::parse_name("nonsense"), None);
    }

    #[test]
    fn switching_the_mode_clears_the_document_and_its_history() {
        with_runtime(|| {
            let session = rich_edit_session_with_text("abc");
            type_text(&session, "de");
            assert!(extensions::undo_depth(&session.state()) > 0);
            assert!(rich_edit_set_math_mode(
                &session,
                RichEditMathMode::MathOnly
            ));
            assert_eq!(rich_edit_plain_text(&session), "");
            assert_eq!(extensions::undo_depth(&session.state()), 0);
            assert_eq!(extensions::redo_depth(&session.state()), 0);
            assert!(session.state().selection().empty());
            // The mode that is already set changes nothing: a re-render, a
            // theme change or a restore cannot empty the editor.
            type_text(&session, "x");
            assert!(!rich_edit_set_math_mode(
                &session,
                RichEditMathMode::MathOnly
            ));
            assert_eq!(rich_edit_plain_text(&session), "x");
        });
    }

    #[test]
    fn the_mode_survives_a_saved_document_and_restores() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_set_mathml(&session, A_FRACTION).expect("MathML reads"));
            let saved = rich_edit_save_document(&session);
            let restored = rich_edit_session();
            assert_eq!(rich_edit_math_mode(&restored), RichEditMathMode::NoMath);
            assert!(rich_edit_restore_document(&restored, &saved));
            assert_eq!(rich_edit_math_mode(&restored), RichEditMathMode::MathOnly);
            // Restoring does not switch the mode, so it does not clear.
            assert!(first_math_position(&restored).is_some());
            assert!(
                rich_edit_get_mathml(&restored)
                    .expect("reads")
                    .contains("mfrac")
            );
        });
    }

    #[test]
    fn a_restored_math_only_session_keeps_typing_as_math() {
        with_runtime(|| {
            let session = math_session();
            type_text(&session, "1/2");
            let saved = rich_edit_save_document(&session);
            let restored = rich_edit_session();
            assert_eq!(rich_edit_math_mode(&restored), RichEditMathMode::NoMath);
            assert!(rich_edit_restore_document(&restored, &saved));
            assert_eq!(rich_edit_math_mode(&restored), RichEditMathMode::MathOnly);
            assert_eq!(rich_edit_plain_text(&restored), "1/2");
            // The restored session builds with the mode that came with the document,
            // not with the mode its plugin was built with.
            type_text(&restored, " ");
            assert!(first_math_position(&restored).is_some());
            assert_eq!(
                saved_formula(&restored).map(|expression| expression.math_syntax()),
                Some(crate::math::MathSyntax::UnicodeMath)
            );
        });
    }

    #[test]
    fn two_sessions_keep_their_own_mode() {
        with_runtime(|| {
            let math = math_session();
            let text = rich_edit_session();
            assert_eq!(rich_edit_math_mode(&math), RichEditMathMode::MathOnly);
            assert_eq!(rich_edit_math_mode(&text), RichEditMathMode::NoMath);
        });
    }

    #[test]
    fn a_fraction_builds_when_a_space_is_typed() {
        with_runtime(|| {
            let session = math_session();
            type_text(&session, "1/2");
            assert!(first_math_position(&session).is_none());
            type_text(&session, " ");
            assert_eq!(rich_edit_plain_text(&session), "$1/2$ ");
            let formula = saved_formula(&session).expect("a formula is in the flow");
            assert_eq!(formula.source(), "1/2");
            assert_eq!(formula.math_syntax(), crate::math::MathSyntax::UnicodeMath);
        });
    }

    #[test]
    fn the_denominator_can_grow_before_it_builds() {
        with_runtime(|| {
            let session = math_session();
            type_text(&session, "1/23");
            assert!(first_math_position(&session).is_none());
            assert_eq!(rich_edit_plain_text(&session), "1/23");
            type_text(&session, " ");
            assert_eq!(rich_edit_plain_text(&session), "$1/23$ ");
        });
    }

    #[test]
    fn an_unfinished_expression_stays_as_typed() {
        with_runtime(|| {
            let session = math_session();
            for typed in ["1/", "x^", "x_", "\\fra", "(a+b"] {
                rich_edit_set_text(&session, "");
                rich_edit_set_selection(&session, 1, 1);
                type_text(&session, typed);
                type_text(&session, " ");
                assert!(
                    first_math_position(&session).is_none(),
                    "{typed} must not become a formula"
                );
                assert_eq!(rich_edit_plain_text(&session), format!("{typed} "));
            }
        });
    }

    #[test]
    fn plain_words_and_scripts_build_only_when_they_are_math() {
        with_runtime(|| {
            let session = math_session();
            type_text(&session, "hello ");
            assert!(first_math_position(&session).is_none());
            rich_edit_set_text(&session, "");
            rich_edit_set_selection(&session, 1, 1);
            type_text(&session, "x^2 ");
            assert_eq!(rich_edit_plain_text(&session), "$x^2$ ");
        });
    }

    #[test]
    fn nothing_is_interpreted_outside_math_mode() {
        with_runtime(|| {
            let session = rich_edit_session();
            type_text(&session, "1/2 ");
            assert!(first_math_position(&session).is_none());
            assert_eq!(rich_edit_plain_text(&session), "1/2 ");
        });
    }

    #[test]
    fn a_built_formula_undoes_to_its_linear_text_and_redoes() {
        with_runtime(|| {
            let session = math_session();
            type_text(&session, "1/2 ");
            assert!(first_math_position(&session).is_some());
            // The trigger space is part of the conversion, so the first undo
            // returns the linear formula and the second removes the typing.
            assert!(rich_edit_undo(&session));
            assert_eq!(rich_edit_plain_text(&session), "1/2");
            assert!(first_math_position(&session).is_none());
            assert!(rich_edit_undo(&session));
            assert_eq!(rich_edit_plain_text(&session), "");
            assert!(rich_edit_redo(&session));
            assert_eq!(rich_edit_plain_text(&session), "1/2");
            assert!(rich_edit_redo(&session));
            assert_eq!(rich_edit_plain_text(&session), "$1/2$ ");
        });
    }

    #[test]
    fn typing_over_a_formula_returns_it_to_linear_text() {
        with_runtime(|| {
            let session = math_session();
            type_text(&session, "1/2 ");
            let at = first_math_position(&session).expect("a formula is in the flow");
            select_math_at(&session, at);
            type_text(&session, "3");
            assert!(first_math_position(&session).is_none());
            assert_eq!(rich_edit_plain_text(&session), "1/23 ");
        });
    }

    #[test]
    fn cjk_text_is_not_mistaken_for_a_formula() {
        with_runtime(|| {
            let session = math_session();
            type_text(&session, "\u{4f60}\u{597d} ");
            assert!(first_math_position(&session).is_none());
            assert_eq!(rich_edit_plain_text(&session), "\u{4f60}\u{597d} ");
        });
    }

    #[test]
    fn set_mathml_replaces_instead_of_appending_and_get_reads_it_back() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_set_mathml(&session, A_FRACTION).expect("reads"));
            let first = rich_edit_get_mathml(&session).expect("reads");
            assert!(first.contains("<mfrac>"), "{first}");
            let square_root = r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><msqrt><mi>x</mi></msqrt></math>"#;
            assert!(rich_edit_set_mathml(&session, square_root).expect("reads"));
            assert_eq!(session.state().doc().child_count(), 1);
            let second = rich_edit_get_mathml(&session).expect("reads");
            assert!(second.contains("<msqrt>"), "{second}");
            assert!(!second.contains("<mfrac>"), "{second}");
            assert_eq!(
                rich_edit_plain_text(&session),
                "$<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><msqrt><mi>x</mi></msqrt></math>$"
            );
        });
    }

    #[test]
    fn a_mathml_formula_keeps_its_original_format() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_set_mathml(&session, A_FRACTION).expect("reads"));
            let formula = saved_formula(&session).expect("a formula is in the flow");
            assert_eq!(formula.math_syntax(), crate::math::MathSyntax::MathMl);
            assert!(formula.source().contains("mfrac"));
        });
    }

    #[test]
    fn get_mathml_is_empty_when_there_is_no_single_current_formula() {
        with_runtime(|| {
            let session = math_session();
            rich_edit_set_text(&session, "abc");
            rich_edit_set_selection(&session, 4, 4);
            assert!(rich_edit_insert_math(&session, &MathExpression::new("x")));
            rich_edit_set_selection(&session, 1, 1);
            assert_eq!(rich_edit_get_mathml(&session).expect("reads"), "");
            rich_edit_set_selection(&session, 5, 5);
            assert!(
                rich_edit_get_mathml(&session)
                    .expect("reads")
                    .contains("<mi>x</mi>")
            );
        });
    }

    #[test]
    fn a_malformed_mathml_leaves_the_document_selection_and_history_alone() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_set_mathml(&session, A_FRACTION).expect("reads"));
            let document = rich_edit_save_document(&session);
            let selection = session.state().selection().from();
            let depth = extensions::undo_depth(&session.state());
            let error = rich_edit_set_mathml(&session, "<math><mfrac></math>").expect_err("broken");
            assert_ne!(error, MathError::ModeOff);
            assert_eq!(rich_edit_save_document(&session), document);
            assert_eq!(session.state().selection().from(), selection);
            assert_eq!(extensions::undo_depth(&session.state()), depth);
        });
    }

    #[test]
    fn a_script_without_its_script_is_refused_and_keeps_the_document() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_set_unicode_math(&session, "1/2").expect("reads"));
            let document = rich_edit_save_document(&session);
            let text = rich_edit_plain_text(&session);
            let error = rich_edit_set_mathml(
                &session,
                r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><msup><mi>x</mi></msup></math>"#,
            )
            .expect_err("a script needs its script");
            assert!(matches!(error, MathError::Syntax(_)));
            assert_eq!(rich_edit_save_document(&session), document);
            assert_eq!(rich_edit_plain_text(&session), text);
        });
    }

    #[test]
    fn a_fenced_group_keeps_its_separators_in_the_document() {
        with_runtime(|| {
            let session = math_session();
            assert!(
                rich_edit_set_mathml(
                    &session,
                    r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mfenced><mn>1</mn><mn>2</mn></mfenced></math>"#,
                )
                .expect("reads")
            );
            assert_eq!(
                rich_edit_get_latex(&session).expect("reads"),
                r"\left(1,2\right)"
            );
        });
    }

    #[test]
    fn a_caret_in_the_text_after_a_formula_inserts_there() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_insert_math(&session, &MathExpression::new("x")));
            type_text(&session, "abcdef");
            // The caret after the c is in the text, not at the formula.
            let state = session.state();
            let doc = state.doc();
            let at = first_math_position(&session).expect("the formula");
            let size = doc.node_at(at).expect("a node there").node_size();
            let caret = at + size + 3;
            let mut tr = state.tr();
            tr.set_selection(TextSelection::create(doc, caret, None));
            session.dispatch(tr).expect("the caret moves");
            assert!(rich_edit_set_unicode_math(&session, "y^2").expect("reads"));
            let text = rich_edit_plain_text(&session);
            assert_eq!(text, "$x$abc$y^2$def");
        });
    }

    #[test]
    fn a_linear_formula_keeps_what_was_typed() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_set_unicode_math(&session, "1/2").expect("reads"));
            let formula = saved_formula(&session).expect("a formula is in the flow");
            assert_eq!(formula.source(), "1/2");
            assert_eq!(formula.math_syntax(), crate::math::MathSyntax::UnicodeMath);
            assert_eq!(rich_edit_get_unicode_math(&session).expect("reads"), "1/2");
            assert!(
                rich_edit_get_mathml(&session)
                    .expect("reads")
                    .contains("<mfrac>")
            );
        });
    }

    #[test]
    fn a_linear_setter_refuses_what_it_cannot_read() {
        with_runtime(|| {
            let session = math_session();
            assert!(rich_edit_set_unicode_math(&session, "1/").is_err());
            assert!(first_math_position(&session).is_none());
            assert_eq!(extensions::undo_depth(&session.state()), 0);
        });
    }
}

/// Runs one structured edit on the formula the caret is in: a character, a
/// fraction, a root, scripts, an integral, a sum, a matrix, or leaving the
/// structure. Returns whether the edit happened.
pub fn rich_edit_math_command(editor: &EditorSession, command: MathCommand) -> bool {
    run_command(editor, command)
}

/// Where the caret stands when it is inside a formula: the document position
/// the formula node starts at, and the selection inside it. `None` when the
/// caret is in the text around formulas.
pub fn rich_edit_math_caret(editor: &EditorSession) -> Option<(usize, MathSelection)> {
    super::rich_edit_math_edit::caret_of(&editor.state())
}

/// Whether the caret is being kept inside a formula.
pub fn rich_edit_is_editing_math(editor: &EditorSession) -> bool {
    super::rich_edit_math_edit::caret_of(&editor.state()).is_some()
}

/// Takes the caret out of the formula it is in, so the editor's ordinary
/// text caret is back. The formula itself is left as it was.
pub fn rich_edit_leave_math(editor: &EditorSession) {
    super::rich_edit_math_edit::leave_formula(editor);
}

/// A signal that changes whenever the structured caret or selection inside a
/// formula moves, so a host readout can follow typing, arrows and commands
/// without re-reading the document on a timer.
pub fn rich_edit_math_wake(editor: &EditorSession) -> Option<Signal<u64>> {
    math_edit_shared(editor).map(|shared| shared.wake_signal())
}

#[cfg(test)]
mod math_edit_tests {
    use super::*;
    use crate::math::{MathGeometry, MathPosition, MathStep, StructureKind};
    use nsh_base::rich_editor::state::{KeyEvent, Transaction};

    fn with_runtime<T>(f: impl FnOnce() -> T) -> T {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        f()
    }

    fn first_math(session: &EditorSession) -> usize {
        let state = session.state();
        let doc = state.doc();
        let mut found = None;
        doc.nodes_between(0, doc.content().size(), &mut |node, offset, _, _| {
            if found.is_none() && is_math_node(node) {
                found = Some(offset);
                return false;
            }
            true
        });
        found.expect("the paragraph has a formula")
    }

    /// The document selection a press inside a formula makes: a node
    /// selection over the formula.
    fn select_node_at(session: &EditorSession, at: usize) {
        let state = session.state();
        let mut tr = state.tr();
        tr.set_selection(NodeSelection::create(state.doc(), at));
        session.dispatch(tr).expect("the node selection applies");
    }

    /// Sets up a session with one formula and the structured-editing plugin.
    fn formula_session(source: &'static str) -> (EditorSession, Arc<MathEditShared>, usize) {
        let session = rich_edit_session_with_text("");
        let edit = ensure_math_edit(&session, RichEditBoxSettings::new());
        edit.set_size(16.0);
        assert!(rich_edit_insert_math(
            &session,
            &MathExpression::new(source)
        ));
        let at = first_math(&session);
        select_node_at(&session, at);
        (session, edit, at)
    }

    fn expression_at(session: &EditorSession, at: usize) -> MathExpression {
        let state = session.state();
        let node = state.doc().node_at(at).expect("a formula starts there");
        expression_of(&node).expect("a math node")
    }

    /// A point inside the band of the caret stop at `position`.
    fn point_of(session: &EditorSession, at: usize, position: &MathPosition) -> (f32, f32) {
        let expression = expression_at(session, at);
        let geometry = MathGeometry::of(&expression, 16.0).expect("the formula lays out");
        let stop = geometry.caret(position).expect("a stop stands there");
        let y = geometry.baseline() - (stop.top - stop.bottom) / 2.0;
        (stop.x as f32 + 0.5, y as f32)
    }

    fn press_at(session: &EditorSession, edit: &Arc<MathEditShared>, at: usize, x: f32, y: f32) {
        edit.note_press(x, y);
        select_node_at(session, at);
    }

    fn press_key(session: &EditorSession, key: &str) -> bool {
        press_key_with(session, key, false)
    }

    fn press_key_with(session: &EditorSession, key: &str, shift: bool) -> bool {
        let state = session.state();
        let mut event = KeyEvent::new(key);
        event.shift = shift;
        let mut transactions: Vec<Transaction> = Vec::new();
        let handled = {
            let mut dispatch = |tr: Transaction| transactions.push(tr);
            state
                .plugins()
                .iter()
                .any(|plugin| plugin.handle_key_down(&state, &event, &mut dispatch))
        };
        for tr in transactions {
            session.dispatch(tr).expect("the key's transaction applies");
        }
        handled
    }

    fn type_text(session: &EditorSession, text: &str) {
        for character in text.chars() {
            let typed = character.to_string();
            let state = session.state();
            let selection = state.selection();
            let (from, to) = (selection.from(), selection.to());
            let mut transactions: Vec<Transaction> = Vec::new();
            let handled = {
                let mut dispatch = |tr: Transaction| transactions.push(tr);
                state
                    .plugins()
                    .iter()
                    .any(|plugin| plugin.handle_text_input(&state, from, to, &typed, &mut dispatch))
            };
            assert!(handled, "the structured editor takes the character");
            for tr in transactions {
                session.dispatch(tr).expect("the typed character applies");
            }
        }
    }

    #[test]
    fn a_press_in_the_numerator_puts_the_caret_there() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a}{b}");
            let position = MathPosition::new(vec![MathStep::Numerator], 0);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            let (pos, selection) =
                rich_edit_math_caret(&session).expect("the caret is in the formula");
            assert_eq!(pos, at);
            assert_eq!(selection.head, position);
            assert!(rich_edit_is_editing_math(&session));
        });
    }

    #[test]
    fn typing_in_the_numerator_edits_only_the_numerator() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a}{b}");
            let position = MathPosition::new(vec![MathStep::Numerator], 1);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            type_text(&session, "c");
            let source = expression_at(&session, at).source().to_owned();
            assert_eq!(source, "\\frac{ac}{b}");
            let (_, selection) = rich_edit_math_caret(&session).expect("still in the formula");
            assert_eq!(
                selection.head,
                MathPosition::new(vec![MathStep::Numerator], 2)
            );
        });
    }

    #[test]
    fn an_edit_is_one_undo_step_and_undo_restores_the_formula() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a}{b}");
            let position = MathPosition::new(vec![MathStep::Numerator], 0);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            type_text(&session, "x");
            assert_eq!(expression_at(&session, at).source(), "\\frac{xa}{b}");
            assert!(rich_edit_undo(&session));
            assert_eq!(expression_at(&session, at).source(), "\\frac{a}{b}");
        });
    }

    #[test]
    fn down_moves_from_the_numerator_to_the_denominator() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a+b}{c+d}");
            let position = MathPosition::new(vec![MathStep::Numerator], 1);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            assert!(press_key(&session, "ArrowDown"));
            let (_, selection) = rich_edit_math_caret(&session).unwrap();
            assert_eq!(selection.head.steps(), &[MathStep::Denominator]);
            assert!(press_key(&session, "ArrowUp"));
            let (_, selection) = rich_edit_math_caret(&session).unwrap();
            assert_eq!(selection.head.steps(), &[MathStep::Numerator]);
        });
    }

    #[test]
    fn backspace_removes_the_character_before_the_caret() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a}{b}");
            let position = MathPosition::new(vec![MathStep::Numerator], 1);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            assert!(press_key(&session, "Backspace"));
            assert_eq!(expression_at(&session, at).source(), "\\frac{}{b}");
        });
    }

    #[test]
    fn escape_leaves_the_formula_for_the_text_after_it() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("x");
            let position = MathPosition::start();
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            assert!(press_key(&session, "Escape"));
            assert!(rich_edit_math_caret(&session).is_none());
            assert_eq!(session.state().selection().from(), at + 1);
        });
    }

    #[test]
    fn escape_first_returns_to_the_formula_then_leaves_it() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a}{b}");
            let (x, y) = point_of(
                &session,
                at,
                &MathPosition::new(vec![MathStep::Numerator], 1),
            );
            press_at(&session, &edit, at, x, y);
            type_text(&session, "c");
            assert!(press_key(&session, "Escape"));
            let (_, selection) =
                rich_edit_math_caret(&session).expect("still in the formula's own slot");
            assert_eq!(selection.head, MathPosition::new(Vec::new(), 1));
            assert!(press_key(&session, "Escape"));
            assert!(rich_edit_math_caret(&session).is_none());
            assert_eq!(session.state().selection().from(), at + 1);
            assert_eq!(expression_at(&session, at).source(), "\\frac{ac}{b}");
        });
    }

    #[test]
    fn the_command_api_wraps_the_previous_item_in_a_superscript() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("x");
            let position = MathPosition::new(vec![], 1);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            assert!(rich_edit_math_command(
                &session,
                MathCommand::Structure(StructureKind::Superscript)
            ));
            assert_eq!(expression_at(&session, at).source(), "x^{}");
            let (_, selection) = rich_edit_math_caret(&session).unwrap();
            assert_eq!(selection.head.steps(), &[MathStep::Superscript]);
            type_text(&session, "2");
            assert_eq!(expression_at(&session, at).source(), "x^{2}");
        });
    }

    #[test]
    fn a_matrix_command_lands_the_caret_in_its_first_cell() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("x");
            let position = MathPosition::new(vec![], 1);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            assert!(rich_edit_math_command(
                &session,
                MathCommand::Structure(StructureKind::Matrix {
                    rows: 2,
                    columns: 2
                })
            ));
            let (_, selection) = rich_edit_math_caret(&session).unwrap();
            assert_eq!(
                selection.head.steps(),
                &[MathStep::Child(1), MathStep::Cell { row: 0, column: 0 }]
            );
            type_text(&session, "a");
            assert!(press_key(&session, "Tab"));
            type_text(&session, "b");
            let source = expression_at(&session, at).source().to_owned();
            assert!(source.contains("a") && source.contains("b"), "{source}");
        });
    }

    fn press_ctrl(session: &EditorSession, key: &str) -> bool {
        let state = session.state();
        let mut event = KeyEvent::new(key);
        event.mod_key = true;
        event.ctrl = true;
        let mut transactions: Vec<Transaction> = Vec::new();
        let handled = {
            let mut dispatch = |tr: Transaction| transactions.push(tr);
            state
                .plugins()
                .iter()
                .any(|plugin| plugin.handle_key_down(&state, &event, &mut dispatch))
        };
        for tr in transactions {
            session.dispatch(tr).expect("the key's transaction applies");
        }
        handled
    }

    #[test]
    fn delete_at_the_root_end_is_consumed_without_changing_the_formula() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("a+b");
            let (x, y) = point_of(&session, at, &MathPosition::new(vec![], 3));
            press_at(&session, &edit, at, x, y);
            assert!(rich_edit_is_editing_math(&session));
            // Plain Delete used to fall through to NSH with the host's node
            // selection still over the formula, which deletes the whole node.
            assert!(press_key(&session, "Delete"));
            assert_eq!(expression_at(&session, at).source(), "a+b");
            assert!(rich_edit_is_editing_math(&session));
            assert_eq!(
                rich_edit_math_caret(&session).unwrap().1.head,
                MathPosition::new(vec![], 3)
            );
            // The Control variants of the deletion keys have the same owner:
            // this editor, never the host's delete-selection command.
            assert!(press_ctrl(&session, "Delete"));
            assert_eq!(expression_at(&session, at).source(), "a+b");
            assert!(rich_edit_is_editing_math(&session));
        });
    }

    #[test]
    fn clipboard_shortcuts_with_a_collapsed_caret_keep_the_formula_and_clipboard() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{ab}{cd}");
            let start = MathPosition::new(vec![MathStep::Numerator], 0);
            let (x, y) = point_of(&session, at, &start);
            press_at(&session, &edit, at, x, y);
            assert!(press_key_with(&session, "ArrowRight", true));
            assert!(press_ctrl(&session, "c"));
            assert_eq!(
                crate::controls::rich_edit_math_edit::test_clipboard_text().as_deref(),
                Some("$a$")
            );
            // Right collapses the selection at its end. Copy and Cut now have
            // nothing to take; both must still be consumed so NSH does not
            // copy or cut the whole formula through its node selection.
            assert!(press_key(&session, "ArrowRight"));
            let collapsed = MathPosition::new(vec![MathStep::Numerator], 1);
            let (_, selection) = rich_edit_math_caret(&session).unwrap();
            assert!(selection.is_collapsed());
            assert_eq!(selection.head, collapsed);
            assert!(press_ctrl(&session, "c"));
            assert_eq!(
                crate::controls::rich_edit_math_edit::test_clipboard_text().as_deref(),
                Some("$a$")
            );
            assert!(press_ctrl(&session, "x"));
            assert_eq!(expression_at(&session, at).source(), "\\frac{ab}{cd}");
            assert_eq!(
                crate::controls::rich_edit_math_edit::test_clipboard_text().as_deref(),
                Some("$a$")
            );
            assert!(rich_edit_is_editing_math(&session));
            let (_, selection) = rich_edit_math_caret(&session).unwrap();
            assert_eq!(selection.head, collapsed);
            assert!(session.state().selection().as_node().is_some());
        });
    }

    #[test]
    fn copy_takes_the_selected_characters_and_cut_removes_them() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("x+bc");
            let (x, y) = point_of(&session, at, &MathPosition::new(vec![], 2));
            press_at(&session, &edit, at, x, y);
            assert!(press_key_with(&session, "ArrowRight", true));
            assert!(press_key_with(&session, "ArrowRight", true));
            assert!(press_ctrl(&session, "c"));
            assert_eq!(
                crate::controls::rich_edit_math_edit::test_clipboard_text().as_deref(),
                Some("$bc$")
            );
            assert_eq!(expression_at(&session, at).source(), "x+bc");
            assert!(press_ctrl(&session, "x"));
            assert_eq!(expression_at(&session, at).source(), "x+");
            assert_eq!(
                crate::controls::rich_edit_math_edit::test_clipboard_text().as_deref(),
                Some("$bc$")
            );
            assert!(rich_edit_undo(&session));
            assert_eq!(expression_at(&session, at).source(), "x+bc");
        });
    }

    #[test]
    fn pasting_latex_inserts_a_structured_formula_at_the_caret() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("x+y");
            let (x, y) = point_of(&session, at, &MathPosition::new(vec![], 2));
            press_at(&session, &edit, at, x, y);
            assert!(session.paste_text("$\\frac{a}{b}$"));
            let at = first_math(&session);
            let source = expression_at(&session, at).source().to_owned();
            assert!(source.contains("\\frac"), "{source}");
            let (_, selection) =
                rich_edit_math_caret(&session).expect("the caret is still in the formula");
            assert_ne!(selection.head, MathPosition::new(vec![], 2));
        });
    }

    #[test]
    fn a_press_in_a_matrix_cell_places_a_caret_there() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}");
            let position = MathPosition::new(vec![MathStep::Cell { row: 0, column: 0 }], 0);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            let (_, selection) =
                rich_edit_math_caret(&session).expect("the matrix cell takes a caret");
            assert_eq!(selection.head, position);
            type_text(&session, "x");
            assert!(expression_at(&session, at).source().contains('x'));
        });
    }

    #[test]
    fn typing_in_a_nested_numerator_changes_only_that_numerator() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a+\\frac{b}{c}}{d}");
            let position = MathPosition::new(
                vec![MathStep::Numerator, MathStep::Child(2), MathStep::Numerator],
                0,
            );
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            let (_, selection) = rich_edit_math_caret(&session).unwrap();
            assert_eq!(selection.head, position);
            type_text(&session, "z");
            assert_eq!(
                expression_at(&session, at).source(),
                "\\frac{a+\\frac{zb}{c}}{d}"
            );
        });
    }

    #[test]
    fn releasing_a_formula_stores_its_unicode_math_and_undo_restores_latex() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a}{b}");
            let (x, y) = point_of(&session, at, &MathPosition::start());
            press_at(&session, &edit, at, x, y);
            let before = expression_at(&session, at);
            assert!(rich_edit_math_command(
                &session,
                MathCommand::ReleaseStructure
            ));
            let after = expression_at(&session, at);
            assert_eq!(after.math_syntax(), crate::math::MathSyntax::UnicodeMath);
            assert_ne!(after.source(), before.source());
            assert_eq!(after.source(), "a/b");
            assert_eq!(after.plain_text(), "$a/b$");
            assert!(rich_edit_undo(&session));
            let restored = expression_at(&session, at);
            assert_eq!(restored.math_syntax(), crate::math::MathSyntax::Latex);
            assert_eq!(restored.source(), before.source());
        });
    }

    #[test]
    fn undo_and_redo_restore_the_caret_and_a_press_moves_it_on_a_selected_formula() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("\\frac{a}{b}");
            let position = MathPosition::new(vec![MathStep::Numerator], 0);
            let (x, y) = point_of(&session, at, &position);
            press_at(&session, &edit, at, x, y);
            type_text(&session, "x");
            assert_eq!(expression_at(&session, at).source(), "\\frac{xa}{b}");
            assert!(rich_edit_undo(&session));
            assert_eq!(expression_at(&session, at).source(), "\\frac{a}{b}");
            let (_, selection) =
                rich_edit_math_caret(&session).expect("undo keeps the caret in the formula");
            assert_eq!(
                selection.head,
                MathPosition::new(vec![MathStep::Numerator], 1)
            );
            assert!(rich_edit_redo(&session));
            assert_eq!(expression_at(&session, at).source(), "\\frac{xa}{b}");
            let (_, selection) =
                rich_edit_math_caret(&session).expect("redo keeps the caret in the formula");
            assert_eq!(
                selection.head,
                MathPosition::new(vec![MathStep::Numerator], 1)
            );
            assert!(rich_edit_undo(&session));
            // The restored formula is already a node selection. A second press
            // makes no transaction in NSH, so the node view attaches the
            // caret itself.
            let target = MathPosition::new(vec![MathStep::Numerator], 1);
            let (x, y) = point_of(&session, at, &target);
            assert!(edit.note_press(x, y));
            let (_, selection) = rich_edit_math_caret(&session)
                .expect("a press on the selected formula attaches the caret");
            assert_eq!(selection.head, target);
            type_text(&session, "c");
            assert_eq!(expression_at(&session, at).source(), "\\frac{ac}{b}");
            let stored =
                rich_edit_math_source(&session).expect("the source and syntax are readable");
            assert_eq!(stored.0, "\\frac{ac}{b}");
            assert_eq!(stored.1, crate::math::MathSyntax::Latex);
        });
    }

    #[test]
    fn leaving_the_formula_clears_the_structured_caret() {
        with_runtime(|| {
            let (session, edit, at) = formula_session("x");
            let (x, y) = point_of(&session, at, &MathPosition::start());
            press_at(&session, &edit, at, x, y);
            assert!(rich_edit_is_editing_math(&session));
            rich_edit_leave_math(&session);
            assert!(!rich_edit_is_editing_math(&session));
        });
    }
}
