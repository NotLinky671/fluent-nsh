//! Structured formula editing inside `RichEditBox`: the caret that stands in
//! a formula's structure, and the keys and typed text that move and change it.
//!
//! The document stays the authority. A formula is a node of the rich
//! document; the caret inside it is a [`MathSelection`] (a position chain and
//! an offset inside one slot), kept by a session plugin and drawn by the
//! formula's node view. While the caret lives in a formula the document
//! selection is a [`NodeSelection`] over that formula node, so the rich
//! editor draws no second caret of its own.
//!
//! Every effective edit rebuilds the formula's AST, writes it back as the
//! node's source in the syntax the node already used, and replaces the node
//! in one transaction. Undo, redo, saving and restoring therefore see an
//! ordinary document edit, and nothing is kept in two places.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_base::rich_editor::{
    extensions::{close_history, is_history_transaction},
    formats::slice_to_text,
    model::{Node, Slice},
    state::{
        EditorState, EditorStateConfig, KeyEvent, NodeSelection, Plugin, PluginKey, PluginSpec,
        PluginState, TextSelection, Transaction, TransactionOrigin,
    },
    view::EditorSession,
};
use nsh_core::element::ClipboardItem;
#[cfg(not(test))]
use nsh_core::element::set_clipboard_item;
use nsh_core::prelude::{Signal, signal};

use crate::controls::rich_edit_box::RichEditBoxSettings;
use crate::math::{
    MAX_EXPRESSION_LEN, MathExpression, MathGeometry, MathInputSyntax, MathMove, MathNode,
    MathPosition, MathSelection, StructureKind, ast_from_latex, delete_backward, delete_forward,
    expression_of, extend_by, extract_selection, formula_source, hit, insert_structure,
    insert_text, is_math_node, math_node, normalize_position, paste_ast, read_math_input, step,
    wrap_previous,
};

/// The key the caret inside a formula is kept under in the session.
pub(crate) const MATH_EDIT_KEY: &str = "fluent-rich-edit-box-math-edit";

/// Where the caret stands in a formula that is being edited.
#[derive(Clone)]
pub(crate) struct MathFocus {
    /// The formula node the caret is in.
    pub node: Node,
    /// The document position the formula node starts at.
    pub pos: usize,
    /// The intra-formula selection.
    pub selection: MathSelection,
}

struct Inner {
    focus: Option<MathFocus>,
    size: f32,
    press: Option<(f32, f32)>,
    enabled: bool,
    focused: bool,
}

/// What the session plugin and the formula's node view share: the caret,
/// the wake-up signal that redraws it, and the editor session it belongs to.
pub(crate) struct MathEditShared {
    inner: Mutex<Inner>,
    wake: Mutex<Option<Signal<u64>>>,
    blink: Mutex<Option<Signal<bool>>>,
    session: Mutex<Option<EditorSession>>,
}

impl MathEditShared {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Inner {
                focus: None,
                size: 16.0,
                press: None,
                enabled: true,
                focused: true,
            }),
            wake: Mutex::new(None),
            blink: Mutex::new(None),
            session: Mutex::new(None),
        })
    }

    pub(crate) fn set_size(&self, size: f32) {
        self.inner.lock().unwrap().size = size;
    }

    /// Whether the control lets the user edit right now. A read-only or
    /// disabled field keeps its formula but shows no caret and takes no edit.
    pub(crate) fn set_enabled(&self, enabled: bool) {
        let mut inner = self.inner.lock().unwrap();
        let changed = inner.enabled != enabled;
        inner.enabled = enabled;
        if !enabled {
            inner.focus = None;
        }
        drop(inner);
        if changed {
            self.notify();
        }
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.inner.lock().unwrap().enabled
    }

    /// Whether the editor has keyboard focus. Losing focus hides the formula
    /// caret without ending the structured session, so returning to the
    /// editor shows the same caret again.
    pub(crate) fn set_focused(&self, focused: bool) {
        let mut inner = self.inner.lock().unwrap();
        if inner.focused == focused {
            return;
        }
        inner.focused = focused;
        drop(inner);
        self.notify();
    }

    pub(crate) fn is_focused(&self) -> bool {
        self.inner.lock().unwrap().focused
    }

    pub(crate) fn size(&self) -> f32 {
        self.inner.lock().unwrap().size
    }

    pub(crate) fn attach_session(&self, session: &EditorSession) {
        *self.session.lock().unwrap() = Some(session.clone());
    }

    pub(crate) fn set_blink(&self, blink: Signal<bool>) {
        *self.blink.lock().unwrap() = Some(blink);
    }

    /// The blink signal the control started, when there is one.
    pub(crate) fn blink_signal(&self) -> Option<Signal<bool>> {
        *self.blink.lock().unwrap()
    }

    /// Hit test a press point, given in the node view's own box, against the
    /// formula's real layout. A block formula is centred in the editor's
    /// width and padded by 4 DIPs, so the offset measured from the editor's
    /// node geometry is taken off the point first.
    fn hit_position(
        &self,
        node: &Node,
        pos: usize,
        size: f32,
        x: f32,
        y: f32,
    ) -> Option<crate::math::MathPosition> {
        let expression = expression_of(node)?;
        let geometry = MathGeometry::of(&expression, size).ok()?;
        let mut x = x;
        let mut y = y;
        if !node.is_inline() {
            let session = self.session.lock().unwrap().clone();
            if let Some(rect) = session.and_then(|session| session.node_rect(pos)) {
                let width = rect.size.width.0 as f64;
                let shift = ((width - geometry.width()) / 2.0).max(0.0);
                x -= shift as f32;
                y -= 4.0;
            }
        }
        hit(&geometry, x as f64, y as f64)
    }

    /// The caret, when the session has one inside a formula.
    pub(crate) fn focus(&self) -> Option<MathFocus> {
        self.inner.lock().unwrap().focus.clone()
    }

    pub(crate) fn clear(&self) {
        let had = self.inner.lock().unwrap().focus.take().is_some();
        if had {
            self.notify();
        }
    }

    /// A press on a formula: the local point is used when the press turns
    /// the document selection on that formula into a node selection.
    ///
    /// When the formula is already a node selection, the editor makes no
    /// transaction for a second press: the node view attaches the caret
    /// here directly and returns `true` so the press is not turned into a
    /// text selection. Returns whether the press was taken this way.
    pub(crate) fn note_press(&self, x: f32, y: f32) -> bool {
        let session = self.session.lock().unwrap().clone();
        let attached = session.is_some_and(|session| {
            let state = session.state();
            let selection = state.selection();
            if selection.as_node().is_none() {
                return false;
            }
            let pos = selection.from();
            let Some(node) = state.doc().node_at(pos).filter(is_math_node) else {
                return false;
            };
            let Some(position) = self.hit_position(&node, pos, self.size(), x, y) else {
                return false;
            };
            let mut inner = self.inner.lock().unwrap();
            inner.press = None;
            inner.focus = Some(MathFocus {
                node,
                pos,
                selection: MathSelection::collapsed(position),
            });
            drop(inner);
            true
        });
        if attached {
            self.notify();
        } else {
            self.inner.lock().unwrap().press = Some((x, y));
        }
        attached
    }

    /// A signal that changes whenever the caret does, so a view reading it
    /// redraws. It belongs to the component that asked first.
    pub(crate) fn wake_signal(&self) -> Signal<u64> {
        let mut guard = self.wake.lock().unwrap();
        if let Some(existing) = *guard
            && existing.try_get().is_some()
        {
            return existing;
        }
        let fresh = signal(0u64);
        *guard = Some(fresh);
        fresh
    }

    fn notify(&self) {
        // Drop the lock before setting: listeners run inside `try_set` and read
        // `wake_signal`, which takes the same lock. The write is also queued
        // for after the current event: a listener that reads the editor state
        // must not run while the editor is still dispatching a transaction.
        let signal = *self.wake.lock().unwrap();
        let Some(signal) = signal else {
            return;
        };
        // Every change queues its own wake-up. A timer belongs to the reactive
        // owner that scheduled it: a press can arrive while the node view is
        // about to be rebuilt, so scheduling under that owner can cancel the
        // only notification of a caret move. The signal itself already has its
        // owning view; the detached timer only delivers the wake.
        drop(nsh_core::element::Owner::detached().run(|| {
            nsh_core::element::set_timeout(Duration::ZERO, move || {
                let next = signal.get_untracked().wrapping_add(1);
                let _ = signal.try_set(next);
            })
        }));
    }

    fn set_focus(&self, focus: MathFocus) {
        self.inner.lock().unwrap().focus = Some(focus);
        self.notify();
    }

    fn set_selection(&self, selection: MathSelection) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(focus) = &mut inner.focus {
            focus.selection = selection;
        }
        drop(inner);
        self.notify();
    }

    fn active_focus(&self, state: &EditorState) -> Option<MathFocus> {
        let focus = self.focus()?;
        let selection = state.selection();
        selection.as_node()?;
        if selection.from() != focus.pos {
            return None;
        }
        let node = state.doc().node_at(focus.pos)?;
        if !is_math_node(&node) || !focus.node.ptr_eq(&node) {
            return None;
        }
        Some(MathFocus {
            node,
            pos: focus.pos,
            selection: focus.selection,
        })
    }

    /// The geometry of the formula the caret is in, at the editing size.
    fn geometry(&self, focus: &MathFocus) -> Option<(MathExpression, MathNode, MathGeometry)> {
        let expression = expression_of(&focus.node)?;
        let latex = expression.latex_source().ok()?;
        let ast = ast_from_latex(&latex).ok()?;
        let geometry = MathGeometry::of(&expression, self.size()).ok()?;
        Some((expression, ast, geometry))
    }

    /// Replaces the formula with `next` in one document transaction and
    /// remembers where the caret stands in it after the edit.
    fn commit(
        &self,
        state: &EditorState,
        focus: &MathFocus,
        next: &MathNode,
        caret: MathSelection,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        self.commit_as(state, focus, next, caret, dispatch, None)
    }

    /// Commits an edit, optionally storing the formula in another input
    /// syntax. Explicit linearisation is the only caller that changes it.
    fn commit_as(
        &self,
        state: &EditorState,
        focus: &MathFocus,
        next: &MathNode,
        caret: MathSelection,
        dispatch: &mut dyn FnMut(Transaction),
        syntax: Option<crate::math::MathSyntax>,
    ) -> bool {
        let Some(expression) = expression_of(&focus.node) else {
            return false;
        };
        let syntax = syntax.unwrap_or_else(|| expression.math_syntax());
        let Ok(source) = formula_source(next, syntax) else {
            return false;
        };
        if source.chars().count() > MAX_EXPRESSION_LEN {
            return false;
        }
        let next_expression = MathExpression::new(source)
            .syntax(syntax)
            .display_mode(expression.mode());
        let Some(next_node) = math_node(state.schema(), &next_expression) else {
            return false;
        };
        let size = focus.node.node_size();
        let mut tr = state.tr();
        if tr
            .replace_range_with(focus.pos, focus.pos + size, next_node.clone())
            .is_err()
        {
            return false;
        }
        tr.set_selection(NodeSelection::create(tr.doc(), focus.pos));
        tr.set_origin(TransactionOrigin::Input);
        tr.scroll_into_view();
        close_history(&mut tr);
        // The formula is read back from its source, where a row of one item
        // has collapsed; the caret must name the slot in that tree.
        let head = normalize_position(next, &caret.head).unwrap_or_else(MathPosition::start);
        let anchor = if caret.is_collapsed() {
            head.clone()
        } else {
            normalize_position(next, &caret.anchor).unwrap_or_else(|| head.clone())
        };
        self.set_focus(MathFocus {
            node: next_node,
            pos: focus.pos,
            selection: MathSelection { anchor, head },
        });
        dispatch(tr);
        true
    }

    /// Leaves the formula for a text caret just before or just after it.
    fn exit_formula(
        &self,
        state: &EditorState,
        pos: usize,
        before: bool,
        dispatch: &mut dyn FnMut(Transaction),
    ) {
        let size = state
            .doc()
            .node_at(pos)
            .map(|node| node.node_size())
            .unwrap_or(1);
        let mut tr = state.tr();
        let at = if before { pos } else { pos + size };
        let at = at.min(tr.doc().content().size());
        tr.set_selection(TextSelection::create(tr.doc(), at, None));
        tr.set_origin(TransactionOrigin::Input);
        self.clear();
        dispatch(tr);
    }

    /// Replaces the selection with `next`, without touching the start slot:
    /// used by the commands that replace a range (a structure over a
    /// selection).
    fn apply_movement(
        &self,
        state: &EditorState,
        focus: &MathFocus,
        event: &KeyEvent,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        let Some(movement) = movement_of(event) else {
            return false;
        };
        let Some((_, ast, geometry)) = self.geometry(focus) else {
            return false;
        };
        let moved = if event.shift {
            extend_by(&geometry, &ast, &focus.selection, movement)
        } else {
            step(&geometry, &ast, &focus.selection, movement)
        };
        if let Some(next) = moved {
            self.set_selection(next);
            return true;
        }
        match movement {
            MathMove::Left => {
                self.exit_formula(state, focus.pos, true, dispatch);
                true
            }
            MathMove::Right | MathMove::Leave => {
                self.exit_formula(state, focus.pos, false, dispatch);
                true
            }
            // Tab and Shift+Tab leave for the next control when the formula
            // has no further slot to give; the editor's own Tab does that.
            MathMove::NextSlot | MathMove::PreviousSlot => {
                self.clear();
                false
            }
            _ => false,
        }
    }

    fn handle_key(
        &self,
        state: &EditorState,
        event: &KeyEvent,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        // Once the caret is inside a formula, the host's node selection is
        // only a way of drawing it. A key this editor leaves unhandled here
        // goes to NSH's default commands, which see that node selection and
        // delete the whole formula. Consume every deletion and clipboard key
        // below, including the no-ops, so only structured edits can change it.
        let Some(focus) = self.active_focus(state) else {
            return false;
        };
        if event.key == "Backspace" || event.key == "Delete" {
            let Some((_, ast, _)) = self.geometry(&focus) else {
                return true;
            };
            let result = if event.key == "Backspace" {
                delete_backward(&ast, &focus.selection)
            } else {
                delete_forward(&ast, &focus.selection)
            };
            if let Some((next, caret)) = result {
                let _ = self.commit(state, &focus, &next, caret, dispatch);
                return true;
            }
            if event.key == "Backspace" && focus.selection.is_collapsed() {
                self.exit_formula(state, focus.pos, true, dispatch);
            }
            return true;
        }
        let control = event.mod_key || event.ctrl;
        if control && !event.alt && !event.meta {
            match event.key.as_str() {
                "a" => {
                    if let Some((_, ast, _)) = self.geometry(&focus) {
                        let all = MathSelection::all(&ast);
                        self.set_selection(all);
                    }
                    return true;
                }
                "c" => {
                    if let Some((_, ast, _)) = self.geometry(&focus) {
                        let _ = copy_formula(&ast, &focus.selection);
                    }
                    return true;
                }
                "x" => {
                    if let Some((_, ast, _)) = self.geometry(&focus)
                        && copy_formula(&ast, &focus.selection)
                        && let Some((next, caret)) = delete_forward(&ast, &focus.selection)
                    {
                        let _ = self.commit(state, &focus, &next, caret, dispatch);
                    }
                    return true;
                }
                _ => return false,
            }
        }
        if event.mod_key || event.ctrl || event.alt || event.meta {
            return false;
        }
        if event.key == "Enter" {
            self.exit_formula(state, focus.pos, false, dispatch);
            return true;
        }
        self.apply_movement(state, &focus, event, dispatch)
    }

    fn handle_text(
        &self,
        state: &EditorState,
        text: &str,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        let Some(focus) = self.active_focus(state) else {
            return false;
        };
        let Some((_, ast, _)) = self.geometry(&focus) else {
            return false;
        };
        let Some((next, caret)) = insert_text(&ast, &focus.selection, text) else {
            return false;
        };
        self.commit(state, &focus, &next, caret, dispatch)
    }

    /// The command a button or a shortcut asks for: wraps or replaces the
    /// selection with a structure, or edits the matrix the caret is in.
    fn handle_command(
        &self,
        state: &EditorState,
        command: MathCommand,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        let Some(focus) = self.active_focus(state) else {
            return false;
        };
        let Some((_, ast, _)) = self.geometry(&focus) else {
            return false;
        };
        match command {
            MathCommand::Typed(ch) => {
                // A character typed through the command API: the same path
                // as keyboard text.
                let mut text = String::new();
                text.push(ch);
                self.handle_text(state, &text, dispatch)
            }
            MathCommand::Structure(kind) => {
                let Some((next, caret)) = insert_structure(&ast, &focus.selection, kind) else {
                    return false;
                };
                self.commit(state, &focus, &next, caret, dispatch)
            }
            MathCommand::Wrap(kind) => {
                let Some((next, caret)) = wrap_previous(&ast, &focus.selection, kind) else {
                    return false;
                };
                self.commit(state, &focus, &next, caret, dispatch)
            }
            MathCommand::AddMatrixRow => {
                let Some((next, caret)) = crate::math::matrix_add_row(&ast, &focus.selection)
                else {
                    return false;
                };
                self.commit(state, &focus, &next, caret, dispatch)
            }
            MathCommand::AddMatrixColumn => {
                let Some((next, caret)) = crate::math::matrix_add_column(&ast, &focus.selection)
                else {
                    return false;
                };
                self.commit(state, &focus, &next, caret, dispatch)
            }
            MathCommand::DeleteMatrixRow => {
                let Some((next, caret)) = crate::math::matrix_delete_row(&ast, &focus.selection)
                else {
                    return false;
                };
                self.commit(state, &focus, &next, caret, dispatch)
            }
            MathCommand::DeleteMatrixColumn => {
                let Some((next, caret)) = crate::math::matrix_delete_column(&ast, &focus.selection)
                else {
                    return false;
                };
                self.commit(state, &focus, &next, caret, dispatch)
            }
            MathCommand::ReleaseStructure => {
                let Some((next, caret)) = crate::math::relinearize(&ast) else {
                    return false;
                };
                // The rebuilt structure is identical, and its stored input is
                // now the UnicodeMath the round trip was checked against.
                self.commit_as(
                    state,
                    &focus,
                    &next,
                    caret,
                    dispatch,
                    Some(crate::math::MathSyntax::UnicodeMath),
                )
            }
            MathCommand::Exit => {
                let Some((_, ast2, geometry)) = self.geometry(&focus) else {
                    return false;
                };
                match step(&geometry, &ast2, &focus.selection, MathMove::Leave) {
                    Some(next) => {
                        self.set_selection(next);
                        true
                    }
                    None => {
                        self.exit_formula(state, focus.pos, false, dispatch);
                        true
                    }
                }
            }
        }
    }
}

/// One structured edit, for a toolbar button or a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MathCommand {
    /// Types one character at the math caret.
    Typed(char),
    /// Puts a structure at the caret (or over the selection).
    Structure(StructureKind),
    /// Wraps the item before the caret: `a` then Superscript is `a^[]`.
    Wrap(crate::math::WrapKind),
    /// Adds a row to the matrix the caret is in.
    AddMatrixRow,
    /// Adds a column to the matrix the caret is in.
    AddMatrixColumn,
    /// Removes the matrix row the caret is in (not the last row).
    DeleteMatrixRow,
    /// Removes the matrix column the caret is in (not the last column).
    DeleteMatrixColumn,
    /// Rewrites the formula through its UnicodeMath linear form.
    ReleaseStructure,
    /// Leaves the structure the caret is in, or the formula.
    Exit,
}

fn movement_of(event: &KeyEvent) -> Option<MathMove> {
    Some(match event.key.as_str() {
        "ArrowLeft" => MathMove::Left,
        "ArrowRight" => MathMove::Right,
        "ArrowUp" => MathMove::Up,
        "ArrowDown" => MathMove::Down,
        "Home" => MathMove::Home,
        "End" => MathMove::End,
        "Tab" if event.shift => MathMove::PreviousSlot,
        "Tab" => MathMove::NextSlot,
        "Escape" => MathMove::Leave,
        _ => return None,
    })
}

/// The session plugin that keeps the caret and answers the keys and typed
/// text that belong to it.
pub(crate) struct MathEditPlugin {
    key: PluginKey,
    shared: Arc<MathEditShared>,
}

impl MathEditPlugin {
    pub(crate) fn new(shared: Arc<MathEditShared>) -> Self {
        Self {
            key: PluginKey::new(MATH_EDIT_KEY),
            shared,
        }
    }
}

impl PluginSpec for MathEditPlugin {
    fn key(&self) -> PluginKey {
        self.key.clone()
    }

    fn init_state(&self, _config: &EditorStateConfig, _state: &EditorState) -> Option<PluginState> {
        Some(self.shared.clone())
    }

    /// Follows the document: a node selection on a formula is the outer
    /// half of the caret, and a press noted by the node view places the
    /// inner half by hit test against the formula's real layout.
    fn apply_state(
        &self,
        tr: &Transaction,
        value: &PluginState,
        _old: &EditorState,
        new: &EditorState,
    ) -> PluginState {
        let mut inner = self.shared.inner.lock().unwrap();
        let press = inner.press.take();
        let selection = new.selection();
        let selected_node = selection.as_node().map(|_| selection.from());
        let math = selected_node.and_then(|pos| {
            new.doc()
                .node_at(pos)
                .filter(is_math_node)
                .map(|node| (pos, node))
        });
        let size = inner.size;
        let mut changed = false;
        match math {
            Some((pos, node)) => {
                // A caret survives revisions of its own formula, but never
                // moves to a different node that happens to start at the same
                // document position. External replacement therefore drops it.
                // Undo and redo restore a new node for the old formula, so the
                // caret is mapped onto the restored tree and kept.
                let same_position = inner.focus.as_ref().is_some_and(|focus| focus.pos == pos);
                let same_node = inner
                    .focus
                    .as_ref()
                    .is_some_and(|focus| focus.node.ptr_eq(&node));
                let keep = same_position && (same_node || is_history_transaction(tr));
                if keep {
                    if !same_node && let Some(focus) = inner.focus.as_mut() {
                        let mapped = expression_of(&node)
                            .and_then(|expression| expression.latex_source().ok())
                            .and_then(|latex| ast_from_latex(&latex).ok())
                            .map(|ast| {
                                let head = normalize_position(&ast, &focus.selection.head)
                                    .unwrap_or_else(MathPosition::start);
                                let anchor = if focus.selection.is_collapsed() {
                                    head.clone()
                                } else {
                                    normalize_position(&ast, &focus.selection.anchor)
                                        .unwrap_or_else(|| head.clone())
                                };
                                MathSelection { anchor, head }
                            });
                        match mapped {
                            Some(selection) => focus.selection = selection,
                            None => inner.focus = None,
                        }
                        changed = true;
                    }
                    let position = inner.focus.as_mut().and_then(|focus| {
                        focus.node = node.clone();
                        let point = press?;
                        self.shared.hit_position(&node, pos, size, point.0, point.1)
                    });
                    if let Some(position) = position
                        && let Some(focus) = inner.focus.as_mut()
                    {
                        focus.selection = MathSelection::collapsed(position);
                        changed = true;
                    }
                } else if let Some(point) = press {
                    let hit_opt = self.shared.hit_position(&node, pos, size, point.0, point.1);
                    if let Some(position) = hit_opt {
                        inner.focus = Some(MathFocus {
                            node,
                            pos,
                            selection: MathSelection::collapsed(position),
                        });
                        changed = true;
                    } else if inner.focus.take().is_some() {
                        changed = true;
                    }
                } else if inner.focus.take().is_some() {
                    changed = true;
                }
            }
            None => {
                if inner.focus.take().is_some() {
                    changed = true;
                }
            }
        }
        drop(inner);
        if changed {
            self.shared.notify();
        }
        value.clone()
    }

    fn handle_key_down(
        &self,
        state: &EditorState,
        event: &KeyEvent,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        self.shared.handle_key(state, event, dispatch)
    }

    fn handle_text_input(
        &self,
        state: &EditorState,
        _from: usize,
        _to: usize,
        text: &str,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        if text.is_empty() {
            return false;
        }
        self.shared.handle_text(state, text, dispatch)
    }

    fn handle_paste(
        &self,
        state: &EditorState,
        slice: &Slice,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        let Some(focus) = self.shared.active_focus(state) else {
            return false;
        };
        let Some((_, ast, _)) = self.shared.geometry(&focus) else {
            return false;
        };
        // `slice_to_text` only flushes a line at the next block boundary, so a
        // one-line paste (a slice holding bare inline text) comes back empty.
        // Read the text children first; block slices still use the formatter.
        let mut raw = String::new();
        let content = &slice.content;
        for index in 0..content.child_count() {
            if let Some(text) = content.child(index).text() {
                raw.push_str(text);
            }
        }
        if raw.is_empty() {
            raw = slice_to_text(slice);
        }
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains('\r') {
            return false;
        }
        let (text, syntax) = if let Some(inner) = trimmed
            .strip_prefix("$$")
            .and_then(|v| v.strip_suffix("$$"))
        {
            (inner.trim(), MathInputSyntax::Latex)
        } else if let Some(inner) = trimmed.strip_prefix('$').and_then(|v| v.strip_suffix('$')) {
            (inner.trim(), MathInputSyntax::Latex)
        } else if trimmed.starts_with('<') {
            (trimmed, MathInputSyntax::MathMl)
        } else {
            (trimmed, MathInputSyntax::UnicodeMath)
        };
        let (next, caret) = if let Ok(input) = read_math_input(text, syntax) {
            let Some(result) = paste_ast(&ast, &focus.selection, &input.ast) else {
                return false;
            };
            result
        } else if syntax == MathInputSyntax::UnicodeMath {
            let Some((next, caret)) = insert_text(&ast, &focus.selection, trimmed) else {
                return false;
            };
            (next, caret)
        } else {
            return false;
        };
        self.shared.commit(state, &focus, &next, caret, dispatch)
    }
}

#[cfg(test)]
thread_local! {
    static TEST_CLIPBOARD: std::cell::RefCell<Option<ClipboardItem>> = const { std::cell::RefCell::new(None) };
}

/// Writes a copied formula. Unit tests keep the item in memory: a test must
/// not replace what a person has on their system clipboard.
fn put_clipboard(item: ClipboardItem) {
    #[cfg(test)]
    {
        TEST_CLIPBOARD.with(|slot| *slot.borrow_mut() = Some(item));
    }
    #[cfg(not(test))]
    {
        drop(set_clipboard_item(item));
    }
}

#[cfg(test)]
pub(crate) fn test_clipboard_text() -> Option<String> {
    TEST_CLIPBOARD.with(|slot| slot.borrow().as_ref().map(|item| item.text.clone()))
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Copies the selected part of `ast` as readable LaTeX between dollar signs.
/// A collapsed caret has nothing to copy and leaves the clipboard alone.
fn copy_formula(ast: &MathNode, selection: &MathSelection) -> bool {
    let Some(fragment) = extract_selection(ast, selection) else {
        return false;
    };
    let Ok(latex) = crate::math::latex_from_ast(&fragment) else {
        return false;
    };
    let text = format!("${}$", latex.trim());
    let mut item = ClipboardItem::default();
    item.html = Some(format!("<code>{}</code>", escape_html(&text)));
    item.text = text;
    put_clipboard(item);
    true
}

/// Gives `editor` the structured-editing plugin and the caret state it uses,
/// reusing the one a previous control installed for the same session.
pub(crate) fn ensure_math_edit(
    editor: &EditorSession,
    settings: RichEditBoxSettings,
) -> Arc<MathEditShared> {
    let key = PluginKey::new(MATH_EDIT_KEY);
    let state = editor.state();
    let shared = state
        .plugin_state(&key)
        .and_then(|value| value.downcast::<MathEditShared>().ok());
    let shared = match shared {
        Some(shared) => shared,
        None => {
            let shared = MathEditShared::new();
            let mut plugins: Vec<Plugin> = state.plugins().to_vec();
            if let Some(index) = plugins
                .iter()
                .position(|plugin| plugin.key().name() == MATH_EDIT_KEY)
            {
                plugins[index] = Arc::new(MathEditPlugin::new(shared.clone()));
            } else {
                plugins.insert(0, Arc::new(MathEditPlugin::new(shared.clone())));
            }
            if let Ok(next) = state.reconfigure(plugins) {
                editor.update_state(next);
            }
            shared
        }
    };
    let size = crate::math::sanitized_size(settings.font_size.get_untracked());
    shared.set_size(size);
    shared.attach_session(editor);
    shared
}

/// The shared editing state of `editor`'s session, when a control has
/// installed it.
pub(crate) fn math_edit_shared(editor: &EditorSession) -> Option<Arc<MathEditShared>> {
    let key = PluginKey::new(MATH_EDIT_KEY);
    editor
        .state()
        .plugin_state(&key)
        .and_then(|value| value.downcast::<MathEditShared>().ok())
}

/// Whether the caret is inside a formula, and where.
pub(crate) fn caret_of(state: &EditorState) -> Option<(usize, MathSelection)> {
    let key = PluginKey::new(MATH_EDIT_KEY);
    let shared = state
        .plugin_state(&key)
        .and_then(|value| value.downcast::<MathEditShared>().ok())?;
    let focus = shared.active_focus(state)?;
    Some((focus.pos, focus.selection))
}

/// Runs one structured command on the caret in `editor`'s session.
pub(crate) fn run_command(editor: &EditorSession, command: MathCommand) -> bool {
    let state = editor.state();
    let Some(shared) = math_edit_shared(editor) else {
        return false;
    };
    let mut tr: Option<Transaction> = None;
    let handled = shared.handle_command(&state, command, &mut |t| tr = Some(t));
    if let Some(tr) = tr {
        if editor.dispatch(tr).is_ok() {
            return handled;
        }
        return false;
    }
    handled
}

/// Removes the structured caret, e.g. when the control drops focus.
pub(crate) fn leave_formula(editor: &EditorSession) {
    if let Some(shared) = math_edit_shared(editor) {
        shared.clear();
    }
}
