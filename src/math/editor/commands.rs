//! Structural edits of a formula: what each command does to the AST and
//! where the caret goes. No NSH types appear here; the session plugin turns
//! what this module returns into a document transaction.

use crate::math::ast::MathNode;

use super::flow::{ordered_selection, parent_item};
use super::position::{
    MathPosition, MathStep, Resolved, is_combining, is_leaf, item_units, leaf_text, resolve,
    slot_at, slot_items, units_of,
};

/// An anchor and a head inside one formula. Both are always legal positions
/// of the formula they belong to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathSelection {
    pub anchor: MathPosition,
    pub head: MathPosition,
}

impl MathSelection {
    /// A caret at `at`.
    pub fn collapsed(at: MathPosition) -> Self {
        Self {
            anchor: at.clone(),
            head: at,
        }
    }

    /// Whether both ends are the same position.
    pub fn is_collapsed(&self) -> bool {
        self.anchor == self.head
    }

    /// The selection ordered from its earlier to its later end.
    pub fn ordered(&self, root: &MathNode) -> Option<(MathPosition, MathPosition)> {
        ordered_selection(root, &self.anchor, &self.head)
    }

    /// A selection covering the whole formula.
    pub fn all(root: &MathNode) -> Self {
        let order = super::flow::reading_order(root);
        let first = order.first().cloned().unwrap_or_else(MathPosition::start);
        let last = order.last().cloned().unwrap_or_else(MathPosition::start);
        Self {
            anchor: first,
            head: last,
        }
    }
}

/// The structures a command can put at the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureKind {
    Fraction,
    SquareRoot,
    Root,
    Superscript,
    Subscript,
    Matrix { rows: usize, columns: usize },
    Integral,
    Sum,
    Product,
    Limit,
    SubSuperscript,
    Delimiter(DelimiterKind),
}

/// The fences a delimiter command puts around its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelimiterKind {
    Parentheses,
    Brackets,
    Braces,
    Vertical,
}

impl DelimiterKind {
    fn fences(self) -> (&'static str, &'static str) {
        match self {
            Self::Parentheses => ("(", ")"),
            Self::Brackets => ("[", "]"),
            Self::Braces => ("{", "}"),
            Self::Vertical => ("|", "|"),
        }
    }
}

/// The UnicodeMath shorthand that builds a structure from the item typed
/// before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrapKind {
    Fraction,
    Superscript,
    Subscript,
}

/// Splits `text` at caret unit `unit`: the byte offset where the unit after
/// `unit` units starts. Combining marks stay with the character they follow.
pub fn split_at_unit(text: &str, unit: usize) -> usize {
    let mut seen = 0usize;
    for (index, c) in text.char_indices() {
        if seen == unit && !is_combining(c) {
            return index;
        }
        if !is_combining(c) {
            seen += 1;
        }
    }
    text.len()
}

/// A leaf of the same kind holding `text`.
fn with_text_like(node: &MathNode, text: String) -> MathNode {
    match node {
        MathNode::Number(_) => MathNode::Number(text),
        MathNode::Identifier(_) => MathNode::Identifier(text),
        MathNode::Operator(_) => MathNode::Operator(text),
        MathNode::Text(_) => MathNode::Text(text),
        MathNode::Function(_) => MathNode::Function(text),
        MathNode::Space(_) => MathNode::Space(0.25),
        other => other.clone(),
    }
}

/// The leaves a typed string stands for: digit runs become numbers, letter
/// runs identifiers, whitespace an explicit space and other symbols
/// operators.
pub fn classify_text(text: &str) -> Vec<MathNode> {
    let mut out: Vec<MathNode> = Vec::new();
    for c in text.chars() {
        if c.is_control() {
            continue;
        }
        if c.is_ascii_digit() {
            if let Some(MathNode::Number(existing)) = out.last_mut() {
                existing.push(c);
            } else {
                out.push(MathNode::Number(c.to_string()));
            }
        } else if c.is_alphabetic() {
            if let Some(MathNode::Identifier(existing)) = out.last_mut() {
                existing.push(c);
            } else {
                out.push(MathNode::Identifier(c.to_string()));
            }
        } else if c.is_whitespace() {
            out.push(MathNode::Space(0.25));
        } else {
            out.push(MathNode::Operator(c.to_string()));
        }
    }
    out
}

/// Merges neighboring number leaves so `1` then `2` stays the number 12.
fn merge_numbers(items: Vec<MathNode>) -> Vec<MathNode> {
    let mut out: Vec<MathNode> = Vec::with_capacity(items.len());
    for item in items {
        if let MathNode::Number(text) = &item
            && let Some(MathNode::Number(previous)) = out.last_mut()
        {
            previous.push_str(text);
            continue;
        }
        out.push(item);
    }
    out
}

/// Merges neighboring number leaves so `1` then `2` stays the number 12,
/// and moves an item index to wherever the merged item landed.
fn merge_numbers_at(items: &mut Vec<MathNode>, index: usize) -> usize {
    let mut out: Vec<MathNode> = Vec::with_capacity(items.len());
    let mut next_index = index;
    for (i, item) in std::mem::take(items).into_iter().enumerate() {
        if let MathNode::Number(text) = &item
            && let Some(MathNode::Number(previous)) = out.last_mut()
        {
            previous.push_str(text);
            if i <= index {
                next_index = next_index.saturating_sub(1);
            }
            continue;
        }
        out.push(item);
    }
    *items = out;
    next_index
}

/// Makes the node at `steps` a row of items and hands the items to `f`.
fn modify_slot(
    root: &mut MathNode,
    steps: &[MathStep],
    f: &mut dyn FnMut(&mut Vec<MathNode>),
) -> bool {
    with_node_mut(root, steps, &mut |node| {
        let items = ensure_row(node);
        f(items);
    })
}

fn ensure_row(node: &mut MathNode) -> &mut Vec<MathNode> {
    if !matches!(node, MathNode::Row(_)) {
        let old = std::mem::replace(node, MathNode::Row(Vec::new()));
        if MathNode::is_empty_row(&old) {
            *node = MathNode::Row(Vec::new());
        } else {
            *node = MathNode::Row(vec![old]);
        }
    }
    match node {
        MathNode::Row(items) => items,
        _ => unreachable!(),
    }
}

/// Runs `f` on the node at `steps`, which may be a structure, a row or a leaf.
fn with_node_mut(
    root: &mut MathNode,
    steps: &[MathStep],
    f: &mut dyn FnMut(&mut MathNode),
) -> bool {
    let Some((first, rest)) = steps.split_first() else {
        f(root);
        return true;
    };
    match root {
        MathNode::Row(items) => {
            if let MathStep::Child(index) = first
                && let Some(item) = items.get_mut(*index)
            {
                return with_node_mut(item, rest, f);
            }
            false
        }
        MathNode::Fraction {
            numerator,
            denominator,
            ..
        } => match first {
            MathStep::Numerator => with_node_mut(numerator, rest, f),
            MathStep::Denominator => with_node_mut(denominator, rest, f),
            _ => false,
        },
        MathNode::Sqrt(body) => match first {
            MathStep::Radicand => with_node_mut(body, rest, f),
            _ => false,
        },
        MathNode::Root { index, body } => match first {
            MathStep::RootIndex => with_node_mut(index, rest, f),
            MathStep::Radicand => with_node_mut(body, rest, f),
            _ => false,
        },
        MathNode::Scripts {
            base,
            subscript,
            superscript,
        } => match first {
            MathStep::Base => with_node_mut(base, rest, f),
            MathStep::Subscript => subscript
                .as_mut()
                .is_some_and(|node| with_node_mut(node, rest, f)),
            MathStep::Superscript => superscript
                .as_mut()
                .is_some_and(|node| with_node_mut(node, rest, f)),
            _ => false,
        },
        MathNode::UnderOver {
            base, under, over, ..
        } => match first {
            MathStep::Base => with_node_mut(base, rest, f),
            MathStep::Under => under
                .as_mut()
                .is_some_and(|node| with_node_mut(node, rest, f)),
            MathStep::Over => over
                .as_mut()
                .is_some_and(|node| with_node_mut(node, rest, f)),
            _ => false,
        },
        MathNode::Accent { base, .. } => match first {
            MathStep::Base => with_node_mut(base, rest, f),
            _ => false,
        },
        MathNode::Delimited { body, .. } | MathNode::Style { body, .. } => match first {
            MathStep::Child(0) => with_node_mut(body, rest, f),
            _ => false,
        },
        MathNode::Matrix { rows, .. } => match first {
            MathStep::Cell { row, column } => rows
                .get_mut(*row)
                .and_then(|cells| cells.get_mut(*column))
                .is_some_and(|cell| with_node_mut(cell, rest, f)),
            _ => false,
        },
        _ => false,
    }
}

/// The caret offset in `position`'s slot measured in the slot's items.
fn slot_offset(root: &MathNode, position: &MathPosition) -> Option<usize> {
    let slot = slot_at(root, position.steps())?;
    let Resolved { index, inner } = resolve(root, position)?;
    let items = slot_items(slot);
    let before: usize = items.iter().take(index).map(item_units).sum();
    Some(before + inner)
}

struct Inserted {
    offset: usize,
    index: usize,
}

/// Inserts `pieces` at `caret`, splitting a leaf the caret stands inside.
fn insert_pieces(
    root: &mut MathNode,
    caret: &MathPosition,
    pieces: Vec<MathNode>,
) -> Option<Inserted> {
    let offset = slot_offset(root, caret)?;
    let res = resolve(root, caret)?;
    let steps = caret.steps().to_vec();
    let mut placed: Option<usize> = None;
    let mut pieces = Some(pieces);
    let ok = modify_slot(root, &steps, &mut |items| {
        let old = std::mem::take(items);
        let mut before = Vec::new();
        let mut after = Vec::new();
        for (i, item) in old.into_iter().enumerate() {
            if i < res.index {
                before.push(item);
            } else if i == res.index && res.inner > 0 && is_leaf(&item) {
                let text = leaf_text(&item);
                let units = item_units(&item);
                let cut = split_at_unit(text, res.inner.min(units));
                if cut > 0 {
                    before.push(with_text_like(&item, text[..cut].to_string()));
                }
                if cut < text.len() {
                    after.push(with_text_like(&item, text[cut..].to_string()));
                }
            } else if i == res.index && res.inner > 0 {
                before.push(item);
            } else {
                after.push(item);
            }
        }
        let index = before.len();
        if let Some(pieces) = pieces.take() {
            before.extend(pieces);
        }
        before.extend(after);
        *items = before;
        placed = Some(merge_numbers_at(items, index));
    });
    if !ok {
        return None;
    }
    Some(Inserted {
        offset,
        index: placed?,
    })
}

/// Deletes caret units `[start, end)` of a slot's items.
fn delete_units_in_items(items: &mut Vec<MathNode>, start: usize, end: usize) {
    let old = std::mem::take(items);
    let mut out = Vec::new();
    let mut offset = 0usize;
    for item in old {
        let units = item_units(&item);
        let (a, b) = (offset, offset + units);
        if b <= start || a >= end {
            out.push(item);
        } else if a >= start && b <= end {
            // fully removed
        } else if is_leaf(&item) {
            let text = leaf_text(&item);
            let cut_start = start.saturating_sub(a).min(units);
            let cut_end = end.saturating_sub(a).min(units);
            let left = &text[..split_at_unit(text, cut_start)];
            let right = &text[split_at_unit(text, cut_end)..];
            let kept = format!("{left}{right}");
            if !kept.is_empty() {
                out.push(with_text_like(&item, kept));
            }
        } else {
            // A structure is one unit; an integer range removes it whole.
            out.push(item);
        }
        offset += units;
    }
    *items = merge_numbers(out);
}

/// Deletes `[start, end)` units within one slot.
fn delete_in_slot(root: &mut MathNode, steps: &[MathStep], start: usize, end: usize) -> bool {
    modify_slot(root, steps, &mut |items| {
        delete_units_in_items(items, start, end);
    })
}

/// Deletes the range between two positions; positions that meet in one slot
/// delete exactly that unit range, a range across structures removes the
/// covered items of their common reading-order slot.
fn delete_range(
    root: &MathNode,
    from: &MathPosition,
    to: &MathPosition,
) -> Option<(MathNode, MathPosition)> {
    let (a, b) = ordered_selection(root, from, to)?;
    if a == b {
        return Some((root.clone(), a));
    }
    if a.steps() == b.steps() {
        let start = slot_offset(root, &a)?;
        let end = slot_offset(root, &b)?;
        if end <= start {
            return Some((root.clone(), a));
        }
        let mut next = root.clone();
        delete_in_slot(&mut next, a.steps(), start, end);
        return Some((next, MathPosition::new(a.steps().to_vec(), start)));
    }
    let order = super::flow::reading_order(root);
    let common = a
        .steps()
        .iter()
        .zip(b.steps())
        .take_while(|(x, y)| x == y)
        .count();
    // The common slot must be a row: step back from a structure the two
    // positions only share as their containing node.
    let mut lca_len = common;
    while lca_len > 0 && !matches!(slot_at(root, &a.steps()[..lca_len]), Some(MathNode::Row(_))) {
        lca_len -= 1;
    }
    let lca: Vec<MathStep> = a.steps()[..lca_len].to_vec();
    let row = match slot_at(root, &lca) {
        Some(node @ MathNode::Row(_)) => node,
        _ => return None,
    };
    let items = slot_items(row);
    let starts: Vec<usize> = {
        let mut out = Vec::new();
        let mut offset = 0usize;
        for item in items {
            out.push(offset);
            offset += item_units(item);
        }
        out.push(offset);
        out
    };
    let item_start = |position: &MathPosition| -> Option<usize> {
        if position.steps() == lca.as_slice() {
            return Some(position.offset());
        }
        let next = position.steps().get(lca.len())?;
        let MathStep::Child(index) = next else {
            return None;
        };
        starts.get(*index).copied()
    };
    let from_offset = item_start(&a)?;
    let mut to_offset = item_start(&b)?;
    // A position inside an item (not at its first boundary) includes that item.
    if to_offset > from_offset {
        let boundary = MathPosition::new(lca.clone(), to_offset);
        let boundary_index = order.iter().position(|p| p == &boundary)?;
        let first_inside = order.get(boundary_index + 1);
        if b.steps() != lca.as_slice() && first_inside != Some(&b) {
            let next = b.steps().get(lca.len())?;
            let MathStep::Child(index) = next else {
                return None;
            };
            to_offset = starts.get(index + 1).copied()?;
        }
    }
    let mut next = root.clone();
    if to_offset > from_offset {
        delete_in_slot(&mut next, &lca, from_offset, to_offset);
    }
    Some((next, MathPosition::new(lca, from_offset)))
}

/// The formula with the selection removed, and the collapsed caret left in
/// its place.
fn remove_selection(
    root: &MathNode,
    selection: &MathSelection,
) -> Option<(MathNode, MathPosition)> {
    if selection.is_collapsed() {
        return Some((root.clone(), selection.head.clone()));
    }
    let (from, to) = selection.ordered(root)?;
    delete_range(root, &from, &to)
}

/// Types `text` at the selection: the selection is replaced and the caret
/// lands after the typed characters, inside the same slot.
pub fn insert_text(
    root: &MathNode,
    selection: &MathSelection,
    text: &str,
) -> Option<(MathNode, MathSelection)> {
    let pieces = classify_text(text);
    if pieces.is_empty() {
        return None;
    }
    let (mut next, caret) = remove_selection(root, selection)?;
    let typed_units = units_of(text);
    let inserted = insert_pieces(&mut next, &caret, pieces)?;
    let after = MathPosition::new(caret.steps().to_vec(), inserted.offset + typed_units);
    Some((next, MathSelection::collapsed(after)))
}

/// Takes the item the caret stands after out of its slot: the item ends at
/// the caret, or the caret is inside the item and the whole item goes.
fn take_previous_item(
    root: &mut MathNode,
    caret: &MathPosition,
) -> Option<(MathNode, MathPosition)> {
    let steps = caret.steps().to_vec();
    let slot = slot_at(root, &steps)?.clone();
    let items = slot_items(&slot);
    let mut acc = 0usize;
    let mut found: Option<(usize, usize)> = None;
    for (index, item) in items.iter().enumerate() {
        let units = item_units(item);
        let (start, end) = (acc, acc + units);
        if end <= caret.offset() {
            found = Some((index, start));
        } else if start < caret.offset() && caret.offset() < end {
            found = Some((index, start));
            break;
        } else {
            break;
        }
        acc = end;
    }
    let (index, start) = found?;
    let mut taken = None;
    let ok = modify_slot(root, &steps, &mut |items| {
        if index < items.len() {
            taken = Some(items.remove(index));
        }
    });
    if !ok {
        return None;
    }
    Some((taken?, MathPosition::new(steps, start)))
}

/// Builds the structure for `kind`; `previous` is the item a script wraps.
fn structure_node(kind: StructureKind, previous: Option<MathNode>) -> (MathNode, Vec<MathStep>) {
    let empty = || Box::new(MathNode::Row(Vec::new()));
    match kind {
        StructureKind::Fraction => (
            MathNode::Fraction {
                numerator: empty(),
                denominator: empty(),
                bar: true,
            },
            vec![MathStep::Numerator],
        ),
        StructureKind::SquareRoot => (MathNode::Sqrt(empty()), vec![MathStep::Radicand]),
        StructureKind::Root => (
            MathNode::Root {
                index: empty(),
                body: empty(),
            },
            vec![MathStep::RootIndex],
        ),
        StructureKind::Superscript => (
            MathNode::Scripts {
                base: Box::new(previous.unwrap_or_else(|| MathNode::Row(Vec::new()))),
                subscript: None,
                superscript: Some(empty()),
            },
            vec![MathStep::Superscript],
        ),
        StructureKind::Subscript => (
            MathNode::Scripts {
                base: Box::new(previous.unwrap_or_else(|| MathNode::Row(Vec::new()))),
                subscript: Some(empty()),
                superscript: None,
            },
            vec![MathStep::Subscript],
        ),
        StructureKind::Matrix { rows, columns } => {
            let rows_count = rows.clamp(1, 8);
            let columns_count = columns.clamp(1, 8);
            (
                MathNode::Matrix {
                    rows: vec![vec![MathNode::Row(Vec::new()); columns_count]; rows_count],
                    open: "(".to_owned(),
                    close: ")".to_owned(),
                },
                vec![MathStep::Cell { row: 0, column: 0 }],
            )
        }
        StructureKind::SubSuperscript => (
            MathNode::Scripts {
                base: Box::new(previous.unwrap_or_else(|| MathNode::Row(Vec::new()))),
                subscript: Some(empty()),
                superscript: Some(empty()),
            },
            vec![MathStep::Superscript],
        ),
        StructureKind::Delimiter(delimiter) => {
            let (open, close) = delimiter.fences();
            (
                MathNode::Delimited {
                    open: open.to_owned(),
                    close: close.to_owned(),
                    body: empty(),
                },
                vec![MathStep::Child(0)],
            )
        }
        StructureKind::Integral
        | StructureKind::Sum
        | StructureKind::Product
        | StructureKind::Limit => {
            let base = match kind {
                StructureKind::Integral => MathNode::Operator("∫".to_owned()),
                StructureKind::Sum => MathNode::Operator("∑".to_owned()),
                StructureKind::Product => MathNode::Operator("∏".to_owned()),
                _ => MathNode::Operator("lim".to_owned()),
            };
            (
                MathNode::UnderOver {
                    base: Box::new(base),
                    under: Some(empty()),
                    over: Some(empty()),
                    accent_over: false,
                    accent_under: false,
                },
                vec![MathStep::Under],
            )
        }
    }
}

/// Puts a structure at the caret (or replaces the selection). A script takes
/// the item ending at the caret as its base when there is one; the caret
/// lands in the new structure's first empty slot.
pub fn insert_structure(
    root: &MathNode,
    selection: &MathSelection,
    kind: StructureKind,
) -> Option<(MathNode, MathSelection)> {
    let (mut next, mut caret) = remove_selection(root, selection)?;
    let wraps = matches!(
        kind,
        StructureKind::Superscript | StructureKind::Subscript | StructureKind::SubSuperscript
    );
    let previous = if wraps {
        match take_previous_item(&mut next, &caret) {
            Some((item, earlier)) => {
                caret = earlier;
                Some(item)
            }
            None => None,
        }
    } else {
        None
    };
    let (structure, path) = if matches!(kind, StructureKind::Superscript | StructureKind::Subscript)
        && let Some(MathNode::Scripts {
            base,
            subscript,
            superscript,
        }) = previous.clone()
    {
        let upper = kind == StructureKind::Superscript;
        if upper && superscript.is_none() {
            (
                MathNode::Scripts {
                    base,
                    subscript,
                    superscript: Some(Box::new(MathNode::Row(Vec::new()))),
                },
                vec![MathStep::Superscript],
            )
        } else if !upper && subscript.is_none() {
            (
                MathNode::Scripts {
                    base,
                    subscript: Some(Box::new(MathNode::Row(Vec::new()))),
                    superscript,
                },
                vec![MathStep::Subscript],
            )
        } else {
            structure_node(kind, previous)
        }
    } else {
        structure_node(kind, previous)
    };
    let inserted = insert_pieces(&mut next, &caret, vec![structure])?;
    let mut steps = caret.steps().to_vec();
    steps.push(MathStep::Child(inserted.index));
    steps.extend(path);
    Some((next, MathSelection::collapsed(MathPosition::new(steps, 0))))
}

/// Builds a fraction, superscript or subscript out of the item typed before
/// the operator (the UnicodeMath `a/b`, `x^2`, `x_i` shorthand).
pub fn wrap_previous(
    root: &MathNode,
    selection: &MathSelection,
    kind: WrapKind,
) -> Option<(MathNode, MathSelection)> {
    if !selection.is_collapsed() {
        return None;
    }
    let mut next = root.clone();
    let (previous, earlier) = take_previous_item(&mut next, &selection.head)?;
    let (structure, path): (MathNode, Vec<MathStep>) = match kind {
        WrapKind::Fraction => (
            MathNode::Fraction {
                numerator: Box::new(previous),
                denominator: Box::new(MathNode::Row(Vec::new())),
                bar: true,
            },
            vec![MathStep::Denominator],
        ),
        WrapKind::Superscript => (
            match previous {
                MathNode::Scripts {
                    base,
                    subscript,
                    superscript: None,
                } => MathNode::Scripts {
                    base,
                    subscript,
                    superscript: Some(Box::new(MathNode::Row(Vec::new()))),
                },
                other => MathNode::Scripts {
                    base: Box::new(other),
                    subscript: None,
                    superscript: Some(Box::new(MathNode::Row(Vec::new()))),
                },
            },
            vec![MathStep::Superscript],
        ),
        WrapKind::Subscript => (
            match previous {
                MathNode::Scripts {
                    base,
                    subscript: None,
                    superscript,
                } => MathNode::Scripts {
                    base,
                    subscript: Some(Box::new(MathNode::Row(Vec::new()))),
                    superscript,
                },
                other => MathNode::Scripts {
                    base: Box::new(other),
                    subscript: Some(Box::new(MathNode::Row(Vec::new()))),
                    superscript: None,
                },
            },
            vec![MathStep::Subscript],
        ),
    };
    let inserted = insert_pieces(&mut next, &earlier, vec![structure])?;
    let mut steps = earlier.steps().to_vec();
    steps.push(MathStep::Child(inserted.index));
    steps.extend(path);
    Some((next, MathSelection::collapsed(MathPosition::new(steps, 0))))
}

/// Deletes the selection, or what stands before the caret.
pub fn delete_backward(
    root: &MathNode,
    selection: &MathSelection,
) -> Option<(MathNode, MathSelection)> {
    if !selection.is_collapsed() {
        let (next, caret) = remove_selection(root, selection)?;
        return Some((next, MathSelection::collapsed(caret)));
    }
    let caret = &selection.head;
    let slot = slot_at(root, caret.steps())?;
    let offset = slot_offset(root, caret)?;
    if offset > 0 {
        let mut next = root.clone();
        let steps = caret.steps().to_vec();
        delete_in_slot(&mut next, &steps, offset - 1, offset);
        return Some((
            next,
            MathSelection::collapsed(MathPosition::new(steps, offset - 1)),
        ));
    }
    // At the start of a slot: step out of the structure, removing it when its
    // inner slot is empty.
    let parent = parent_item(root, caret)?;
    if slot_items(slot).is_empty() {
        let mut next = root.clone();
        modify_slot(&mut next, &parent.slot_steps, &mut |items| {
            if parent.index < items.len() {
                items.remove(parent.index);
            }
        });
        return Some((
            next,
            MathSelection::collapsed(MathPosition::new(parent.slot_steps, parent.offset)),
        ));
    }
    Some((
        root.clone(),
        MathSelection::collapsed(MathPosition::new(parent.slot_steps, parent.offset)),
    ))
}

/// Deletes the selection, or the unit after the caret.
pub fn delete_forward(
    root: &MathNode,
    selection: &MathSelection,
) -> Option<(MathNode, MathSelection)> {
    if !selection.is_collapsed() {
        let (next, caret) = remove_selection(root, selection)?;
        return Some((next, MathSelection::collapsed(caret)));
    }
    let caret = &selection.head;
    let slot = slot_at(root, caret.steps())?;
    let offset = slot_offset(root, caret)?;
    let total: usize = slot_items(slot).iter().map(item_units).sum();
    if offset < total {
        let mut next = root.clone();
        let steps = caret.steps().to_vec();
        delete_in_slot(&mut next, &steps, offset, offset + 1);
        return Some((
            next,
            MathSelection::collapsed(MathPosition::new(steps, offset)),
        ));
    }
    let parent = parent_item(root, caret)?;
    if slot_items(slot).is_empty() {
        let mut next = root.clone();
        modify_slot(&mut next, &parent.slot_steps, &mut |items| {
            if parent.index < items.len() {
                items.remove(parent.index);
            }
        });
        return Some((
            next,
            MathSelection::collapsed(MathPosition::new(parent.slot_steps, parent.offset)),
        ));
    }
    Some((
        root.clone(),
        MathSelection::collapsed(MathPosition::new(parent.slot_steps, parent.offset + 1)),
    ))
}

/// The nearest matrix cell a position stands in: its matrix path, row, column.
fn cell_context(root: &MathNode, position: &MathPosition) -> Option<(Vec<MathStep>, usize, usize)> {
    let steps = position.steps();
    for k in (0..steps.len()).rev() {
        if let MathStep::Cell { row, column } = &steps[k] {
            let prefix = steps[..k].to_vec();
            if matches!(slot_at(root, &prefix), Some(MathNode::Matrix { .. })) {
                return Some((prefix, *row, *column));
            }
        }
    }
    None
}

/// Adds an empty row below the caret's matrix row.
pub fn matrix_add_row(
    root: &MathNode,
    selection: &MathSelection,
) -> Option<(MathNode, MathSelection)> {
    let (prefix, row, column) = cell_context(root, &selection.head)?;
    let mut next = root.clone();
    let mut added = None;
    let ok = with_node_mut(&mut next, &prefix, &mut |node| {
        if let MathNode::Matrix { rows, .. } = node {
            let at = row + 1;
            if at <= rows.len() {
                let columns = rows.first().map(Vec::len).unwrap_or(column + 1);
                rows.insert(at, vec![MathNode::Row(Vec::new()); columns]);
                added = Some(at);
            }
        }
    });
    let at = added.filter(|_| ok)?;
    let mut steps = prefix;
    steps.push(MathStep::Cell { row: at, column });
    Some((next, MathSelection::collapsed(MathPosition::new(steps, 0))))
}

/// Adds an empty column to the right of the caret's matrix column.
pub fn matrix_add_column(
    root: &MathNode,
    selection: &MathSelection,
) -> Option<(MathNode, MathSelection)> {
    let (prefix, row, column) = cell_context(root, &selection.head)?;
    let mut next = root.clone();
    let mut columns_after = None;
    let ok = with_node_mut(&mut next, &prefix, &mut |node| {
        if let MathNode::Matrix { rows, .. } = node {
            let mut added = None;
            for cells in rows.iter_mut() {
                let at = (column + 1).min(cells.len());
                cells.insert(at, MathNode::Row(Vec::new()));
                added = Some(at);
            }
            columns_after = added;
        }
    });
    let at = columns_after.filter(|_| ok)?;
    let mut steps = prefix;
    steps.push(MathStep::Cell { row, column: at });
    Some((next, MathSelection::collapsed(MathPosition::new(steps, 0))))
}

/// The formula source for `node`, keeping the same `syntax`.
/// Deletes the caret row. A one-row matrix is kept: there would be no table
/// left, so the command refuses and the caret stays where it is.
pub fn matrix_delete_row(
    root: &MathNode,
    selection: &MathSelection,
) -> Option<(MathNode, MathSelection)> {
    let (prefix, row, column) = cell_context(root, &selection.head)?;
    let mut next = root.clone();
    let mut placed = None;
    let ok = with_node_mut(&mut next, &prefix, &mut |node| {
        if let MathNode::Matrix { rows, .. } = node
            && rows.len() > 1
        {
            rows.remove(row);
            placed = Some((
                row.min(rows.len() - 1),
                column.min(rows[0].len().saturating_sub(1)),
            ));
        }
    });
    let (row, column) = placed.filter(|_| ok)?;
    let mut steps = prefix;
    steps.push(MathStep::Cell { row, column });
    Some((next, MathSelection::collapsed(MathPosition::new(steps, 0))))
}

/// Deletes the caret column from every row, keeping at least one column.
pub fn matrix_delete_column(
    root: &MathNode,
    selection: &MathSelection,
) -> Option<(MathNode, MathSelection)> {
    let (prefix, row, column) = cell_context(root, &selection.head)?;
    let mut next = root.clone();
    let mut placed = None;
    let ok = with_node_mut(&mut next, &prefix, &mut |node| {
        if let MathNode::Matrix { rows, .. } = node
            && !rows.is_empty()
            && rows
                .iter()
                .all(|cells| cells.len() > 1 && column < cells.len())
        {
            for cells in rows.iter_mut() {
                cells.remove(column);
            }
            placed = Some((row.min(rows.len() - 1), column.min(rows[0].len() - 1)));
        }
    });
    let (row, column) = placed.filter(|_| ok)?;
    let mut steps = prefix;
    steps.push(MathStep::Cell { row, column });
    Some((next, MathSelection::collapsed(MathPosition::new(steps, 0))))
}

/// Explicitly rewrites a structure as UnicodeMath and builds it again from
/// that text. Refuses unless the rebuilt structure is identical: releasing
/// a structure is an undoable edit, never a lossy conversion.
pub fn relinearize(root: &MathNode) -> Option<(MathNode, MathSelection)> {
    let source = crate::math::unicode_math_from_ast(root).ok()?;
    let rebuilt = crate::math::ast_from_unicode_math(&source).ok()?;
    if &rebuilt != root {
        return None;
    }
    let head = super::flow::reading_order(&rebuilt)
        .into_iter()
        .next()
        .unwrap_or_else(MathPosition::start);
    Some((rebuilt, MathSelection::collapsed(head)))
}

/// The structure of the selected characters and items, for copying a
/// formula or a part of one out. A selection inside one slot yields that
/// slot's fragment; the whole formula yields the formula; a selection
/// across slots falls back to the whole structure's linear form.
pub fn extract_selection(root: &MathNode, selection: &MathSelection) -> Option<MathNode> {
    let (from, to) = selection.ordered(root)?;
    if from == to {
        return None;
    }
    let order = super::flow::reading_order(root);
    if order.first() == Some(&from) && order.last() == Some(&to) {
        return Some(root.clone());
    }
    if from.steps() != to.steps() {
        return Some(root.clone());
    }
    let slot = slot_at(root, from.steps())?;
    let items = slot_items(slot);
    let mut out = Vec::new();
    let mut offset = 0usize;
    for item in items {
        let units = item_units(item);
        let (start, end) = (offset, offset + units);
        if end <= from.offset() || start >= to.offset() {
            offset = end;
            continue;
        }
        if is_leaf(item) {
            let text = leaf_text(item);
            let a = from.offset().saturating_sub(start).min(units);
            let b = to.offset().saturating_sub(start).min(units);
            let kept = text[split_at_unit(text, a)..split_at_unit(text, b)].to_owned();
            if !kept.is_empty() {
                out.push(with_text_like(item, kept));
            }
        } else if start >= from.offset() && end <= to.offset() {
            out.push(item.clone());
        }
        offset = end;
    }
    Some(MathNode::Row(out))
}

/// Replaces the selection with an already-parsed fragment, used by paste.
/// Rows are spliced into the slot, so pasting `x+1` is three items, not a
/// nested row; every other structure stays one item.
pub fn paste_ast(
    root: &MathNode,
    selection: &MathSelection,
    fragment: &MathNode,
) -> Option<(MathNode, MathSelection)> {
    let (mut next, caret) = remove_selection(root, selection)?;
    let (pieces, units) = match fragment {
        MathNode::Row(items) => (items.clone(), items.iter().map(item_units).sum::<usize>()),
        other => (vec![other.clone()], item_units(other)),
    };
    if pieces.is_empty() {
        return Some((next, MathSelection::collapsed(caret)));
    }
    let inserted = insert_pieces(&mut next, &caret, pieces)?;
    let after = MathPosition::new(caret.steps().to_vec(), inserted.offset + units);
    Some((next, MathSelection::collapsed(after)))
}

pub fn formula_source(
    node: &MathNode,
    syntax: crate::math::MathSyntax,
) -> Result<String, crate::math::MathError> {
    match syntax {
        crate::math::MathSyntax::Latex => crate::math::latex_from_ast(node),
        crate::math::MathSyntax::UnicodeMath => crate::math::unicode_math_from_ast(node),
        crate::math::MathSyntax::MathMl => {
            crate::math::mathml_from_ast(node, crate::math::MathDisplayMode::Inline)
        }
    }
}

/// A script target's node, used to check the structure commands.
pub fn script_base(node: &MathNode) -> Option<&MathNode> {
    if let MathNode::Scripts { base, .. } = node {
        Some(base)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{
        MathDisplayMode, MathExpression, MathSyntax, ast_from_latex, latex_from_ast, typeset,
    };

    fn ast(source: &str) -> MathNode {
        ast_from_latex(source).unwrap()
    }

    fn type_text(
        root: &MathNode,
        selection: &MathSelection,
        text: &str,
    ) -> (MathNode, MathSelection) {
        insert_text(root, selection, text).expect("text inserts")
    }

    /// The same position in the sibling slot the last step names.
    fn swap_last(position: &MathPosition, step: MathStep) -> MathPosition {
        let mut steps = position.steps().to_vec();
        steps.pop();
        steps.push(step);
        MathPosition::new(steps, 0)
    }
    fn round_trip(root: &MathNode) {
        let latex = latex_from_ast(root).expect("writes LaTeX");
        let parsed = ast_from_latex(&latex).expect("parses back");
        let expression = MathExpression::new(latex.clone()).display_mode(MathDisplayMode::Inline);
        typeset(&expression, MathDisplayMode::Inline).expect("typesets");
        assert!(
            !matches!(parsed, MathNode::Row(ref items) if items.is_empty())
                || latex.trim().is_empty()
        );
    }

    #[test]
    fn typing_digits_makes_a_number_and_moves_the_caret() {
        let root = MathNode::Row(vec![]);
        let (one, sel) = type_text(&root, &MathSelection::collapsed(MathPosition::start()), "1");
        assert_eq!(one, MathNode::Row(vec![MathNode::Number("1".to_owned())]));
        assert_eq!(sel.head.offset(), 1);
        let (two, sel) = type_text(&one, &sel, "2");
        assert_eq!(two, MathNode::Row(vec![MathNode::Number("12".to_owned())]));
        assert_eq!(sel.head.offset(), 2);
        let (plus, sel) = type_text(&two, &sel, "+");
        let (x, _) = type_text(&plus, &sel, "x");
        round_trip(&x);
        assert_eq!(latex_from_ast(&x).unwrap(), "12+x");
    }

    #[test]
    fn typing_in_the_middle_of_a_number_splits_and_rejoins_it() {
        let root = ast("12");
        let selection = MathSelection::collapsed(MathPosition::new(Vec::new(), 1));
        let (next, sel) = type_text(&root, &selection, "3");
        assert_eq!(latex_from_ast(&next).unwrap(), "132");
        assert_eq!(sel.head.offset(), 2);
    }

    #[test]
    fn a_slash_after_a_turns_it_into_a_fraction_and_types_the_denominator() {
        let root = ast("a");
        let caret = MathSelection::collapsed(MathPosition::new(Vec::new(), 1));
        let (fraction, sel) = wrap_previous(&root, &caret, WrapKind::Fraction).expect("wraps");
        assert!(sel.head.offset() == 0);
        let (typed, sel) = type_text(&fraction, &sel, "b");
        let text = latex_from_ast(&typed).unwrap();
        assert_eq!(text, r"\frac{a}{b}");
        assert_eq!(sel.head.offset(), 1);
        round_trip(&typed);
    }

    #[test]
    fn scripts_wrap_the_previous_item_or_stand_empty() {
        let root = ast("x");
        let caret = MathSelection::collapsed(MathPosition::new(Vec::new(), 1));
        let (scripts, sel) = wrap_previous(&root, &caret, WrapKind::Superscript).unwrap();
        let (power, _) = type_text(&scripts, &sel, "2");
        assert_eq!(latex_from_ast(&power).unwrap(), "x^{2}");
        let empty = MathNode::Row(vec![]);
        let (scripts, _) = insert_structure(
            &empty,
            &MathSelection::collapsed(MathPosition::start()),
            StructureKind::Subscript,
        )
        .unwrap();
        assert_eq!(latex_from_ast(&scripts).unwrap(), "{}_{}");
        round_trip(&scripts);
    }

    #[test]
    fn a_fraction_starts_with_an_empty_numerator_and_denominator() {
        let root = MathNode::Row(vec![]);
        let (fraction, sel) = insert_structure(
            &root,
            &MathSelection::collapsed(MathPosition::start()),
            StructureKind::Fraction,
        )
        .unwrap();
        assert_eq!(latex_from_ast(&fraction).unwrap(), r"\frac{}{}");
        assert!(sel.head.steps().contains(&MathStep::Numerator));
        assert_eq!(sel.head.offset(), 0);
        let (with_num, sel) = type_text(&fraction, &sel, "a");
        assert!(sel.head.steps().contains(&MathStep::Numerator));
        assert_eq!(latex_from_ast(&with_num).unwrap(), r"\frac{a}{}");
        // The two slots are independent: typing the denominator leaves the
        // numerator alone.
        let denominator = MathSelection::collapsed(swap_last(&sel.head, MathStep::Denominator));
        let (typed, _) = type_text(&with_num, &denominator, "b");
        assert_eq!(latex_from_ast(&typed).unwrap(), r"\frac{a}{b}");
        round_trip(&typed);
    }

    #[test]
    fn a_root_and_a_root_index_are_typed_in_their_own_slots() {
        let root = MathNode::Row(vec![]);
        let (sqrt, sel) = insert_structure(
            &root,
            &MathSelection::collapsed(MathPosition::start()),
            StructureKind::SquareRoot,
        )
        .unwrap();
        let (body, _) = type_text(&sqrt, &sel, "x");
        assert_eq!(latex_from_ast(&body).unwrap(), r"\sqrt{x}");
        let (nth, sel) = insert_structure(
            &root,
            &MathSelection::collapsed(MathPosition::start()),
            StructureKind::Root,
        )
        .unwrap();
        assert!(sel.head.steps().contains(&MathStep::RootIndex));
        let (index, sel) = type_text(&nth, &sel, "3");
        assert!(sel.head.steps().contains(&MathStep::RootIndex));
        assert_eq!(latex_from_ast(&index).unwrap(), r"\sqrt[3]{}");
        // The radicand is its own slot, entered on its own.
        let radicand = MathSelection::collapsed(swap_last(&sel.head, MathStep::Radicand));
        let (full, _) = type_text(&index, &radicand, "y");
        assert_eq!(latex_from_ast(&full).unwrap(), r"\sqrt[3]{y}");
        round_trip(&full);
    }

    #[test]
    fn backspace_removes_a_typed_character_then_the_whole_structure() {
        let root = MathNode::Row(vec![]);
        let (fraction, mut sel) = insert_structure(
            &root,
            &MathSelection::collapsed(MathPosition::start()),
            StructureKind::Fraction,
        )
        .unwrap();
        let (typed, s) = type_text(&fraction, &sel, "a");
        sel = s;
        let (back, sel) = delete_backward(&typed, &sel).unwrap();
        assert_eq!(latex_from_ast(&back).unwrap(), r"\frac{}{}");
        assert!(sel.head.steps().contains(&MathStep::Numerator));
        // Backspace in an empty inner slot removes the whole fraction.
        let (removed, sel) = delete_backward(&back, &sel).unwrap();
        assert_eq!(latex_from_ast(&removed).unwrap(), "");
        assert_eq!(sel.head, MathPosition::start());
    }

    #[test]
    fn delete_forward_removes_the_unit_after_the_caret() {
        let root = ast("a+b");
        let sel = MathSelection::collapsed(MathPosition::new(Vec::new(), 0));
        let (next, sel2) = delete_forward(&root, &sel).unwrap();
        assert_eq!(latex_from_ast(&next).unwrap(), "+b");
        assert_eq!(sel2.head.offset(), 0);
        let (next, _) = delete_forward(&next, &sel2).unwrap();
        assert_eq!(latex_from_ast(&next).unwrap(), "b");
    }

    #[test]
    fn a_selection_within_a_slot_is_replaced_by_typing() {
        let root = ast("a+b");
        let selection = MathSelection {
            anchor: MathPosition::new(Vec::new(), 0),
            head: MathPosition::new(Vec::new(), 3),
        };
        let (next, sel) = type_text(&root, &selection, "c");
        assert_eq!(latex_from_ast(&next).unwrap(), "c");
        assert_eq!(sel.head.offset(), 1);
    }

    #[test]
    fn selecting_into_a_fraction_and_deleting_removes_the_covered_item() {
        let root = ast(r"\frac{a}{b}+c");
        let order = super::super::flow::reading_order(&root);
        let numerator = order
            .iter()
            .find(|p| p.steps().contains(&MathStep::Numerator))
            .unwrap()
            .clone();
        let end = MathPosition::new(Vec::new(), 2);
        let selection = MathSelection {
            anchor: numerator,
            head: end,
        };
        let (next, sel) = delete_backward(&root, &selection).unwrap();
        assert_eq!(latex_from_ast(&next).unwrap(), "c");
        assert_eq!(sel.head, MathPosition::new(Vec::new(), 0));
    }

    #[test]
    fn a_matrix_grows_rows_and_columns_from_the_caret_cell() {
        let root = MathNode::Row(vec![]);
        let (matrix, sel) = insert_structure(
            &root,
            &MathSelection::collapsed(MathPosition::start()),
            StructureKind::Matrix {
                rows: 2,
                columns: 2,
            },
        )
        .unwrap();
        let (typed, sel) = type_text(&matrix, &sel, "a");
        let (wider, _) = matrix_add_column(&typed, &sel).unwrap();
        let (taller, sel) = matrix_add_row(&wider, &sel).unwrap();
        assert!(
            sel.head
                .steps()
                .contains(&MathStep::Cell { row: 1, column: 0 })
        );
        match &taller {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { rows, .. } => {
                    assert_eq!(rows.len(), 3);
                    assert!(rows.iter().all(|r| r.len() == 3));
                }
                other => panic!("expected matrix, got {other:?}"),
            },
            other => panic!("expected row, got {other:?}"),
        }
        round_trip(&taller);
    }

    #[test]
    fn integral_and_sum_carry_their_two_limits() {
        let root = MathNode::Row(vec![]);
        let (integral, sel) = insert_structure(
            &root,
            &MathSelection::collapsed(MathPosition::start()),
            StructureKind::Integral,
        )
        .unwrap();
        assert!(sel.head.steps().contains(&MathStep::Under));
        let (typed, sel) = type_text(&integral, &sel, "0");
        let (upper, _) = insert_structure(&typed, &sel, StructureKind::Sum).unwrap();
        round_trip(&typed);
        round_trip(&upper);
    }

    #[test]
    fn formula_source_keeps_unicode_math_when_the_node_was_written_in_it() {
        let root = ast(r"\frac{a+b}{c}");
        let source = formula_source(&root, MathSyntax::UnicodeMath).unwrap();
        assert!(!source.is_empty());
    }

    #[test]
    fn product_limit_and_subsuperscript_offer_both_scripts() {
        for kind in [
            StructureKind::Product,
            StructureKind::Limit,
            StructureKind::SubSuperscript,
        ] {
            let root = MathNode::Row(vec![]);
            let (built, _sel) = insert_structure(
                &root,
                &MathSelection::collapsed(MathPosition::start()),
                kind,
            )
            .unwrap();
            let both = match &built {
                MathNode::Row(items) => match &items[0] {
                    MathNode::UnderOver { under, over, .. } => under.is_some() && over.is_some(),
                    MathNode::Scripts {
                        subscript,
                        superscript,
                        ..
                    } => subscript.is_some() && superscript.is_some(),
                    other => panic!("unexpected {kind:?}: {other:?}"),
                },
                other => panic!("unexpected {kind:?}: {other:?}"),
            };
            assert!(both, "{kind:?} offers both script slots");
            round_trip(&built);
        }
        let (powered, _) = insert_structure(
            &ast("x"),
            &MathSelection::collapsed(MathPosition::new(Vec::new(), 1)),
            StructureKind::Superscript,
        )
        .unwrap();
        let (both, _) = insert_structure(
            &powered,
            &MathSelection::collapsed(MathPosition::new(Vec::new(), 1)),
            StructureKind::Subscript,
        )
        .unwrap();
        match &both {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 1, "a subscript joins the existing scripts")
            }
            _ => panic!("expected a row"),
        }
        assert_eq!(latex_from_ast(&both).unwrap(), "x_{}^{}");
    }

    #[test]
    fn all_four_delimiters_hold_their_body_in_one_slot() {
        for kind in [
            DelimiterKind::Parentheses,
            DelimiterKind::Brackets,
            DelimiterKind::Braces,
            DelimiterKind::Vertical,
        ] {
            let (built, sel) = insert_structure(
                &MathNode::Row(vec![]),
                &MathSelection::collapsed(MathPosition::start()),
                StructureKind::Delimiter(kind),
            )
            .unwrap();
            assert_eq!(sel.head.steps(), &[MathStep::Child(0), MathStep::Child(0)]);
            let (typed, _) = type_text(&built, &sel, "a+b");
            round_trip(&typed);
            let (empty, _) =
                insert_structure(&typed, &sel, StructureKind::Delimiter(kind)).unwrap();
            assert!(latex_from_ast(&empty).is_ok());
        }
    }

    #[test]
    fn deleting_a_matrix_column_keeps_every_row_and_its_contents() {
        let root = ast(r"\begin{pmatrix}xa & yb \\ c & d\end{pmatrix}");
        let caret = MathSelection::collapsed(MathPosition::new(
            vec![MathStep::Cell { row: 0, column: 1 }],
            0,
        ));
        // Every command commits the canonical LaTeX and reads it back again.
        // Reparse here too: an AST-only test would miss a serializer dropping a row.
        let stored = |node: &MathNode| ast_from_latex(&latex_from_ast(node).unwrap()).unwrap();
        let (taller, row_sel) = matrix_add_row(&root, &caret).unwrap();
        let taller = stored(&taller);
        let (root, caret) = matrix_delete_row(&taller, &row_sel).unwrap();
        let root = stored(&root);
        let (wide, wide_sel) = matrix_add_column(&root, &caret).unwrap();
        let wide = stored(&wide);
        assert_eq!(
            latex_from_ast(&wide).unwrap(),
            r"\begin{pmatrix}xa & yb &  \\ c & d & \kern0em\end{pmatrix}"
        );
        let (next, caret) = matrix_delete_column(&wide, &wide_sel).unwrap();
        assert_eq!(
            latex_from_ast(&next).unwrap(),
            r"\begin{pmatrix}xa & yb \\ c & d\end{pmatrix}"
        );
        assert_eq!(caret.head.steps(), &[MathStep::Cell { row: 1, column: 1 }]);
    }

    #[test]
    fn deleting_a_matrix_row_or_column_stops_at_the_last_one() {
        let (matrix, sel) = insert_structure(
            &MathNode::Row(vec![]),
            &MathSelection::collapsed(MathPosition::start()),
            StructureKind::Matrix {
                rows: 2,
                columns: 3,
            },
        )
        .unwrap();
        let (fewer_rows, row_sel) = matrix_delete_row(&matrix, &sel).unwrap();
        let (fewer_cols, col_sel) = matrix_delete_column(&matrix, &sel).unwrap();
        let shape = |root: &MathNode| match root {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { rows, .. } => (rows.len(), rows[0].len()),
                other => panic!("expected matrix, got {other:?}"),
            },
            other => panic!("expected row, got {other:?}"),
        };
        assert_eq!(shape(&fewer_rows), (1, 3));
        assert_eq!(shape(&fewer_cols), (2, 2));
        assert_eq!(
            row_sel.head.steps().last(),
            Some(&MathStep::Cell { row: 0, column: 0 })
        );
        assert_eq!(
            col_sel.head.steps().last(),
            Some(&MathStep::Cell { row: 0, column: 0 })
        );
        assert!(
            matrix_delete_row(&fewer_rows, &row_sel).is_none(),
            "the last row stays"
        );
        let (one_col, _) = matrix_delete_column(&fewer_cols, &col_sel).unwrap();
        assert!(
            matrix_delete_column(&one_col, &col_sel).is_none(),
            "the last column stays"
        );
        round_trip(&fewer_cols);
    }

    #[test]
    fn linearizing_keeps_the_structure_and_moves_to_its_start() {
        let root = ast(r"\frac{a+b}{\sqrt{c}}");
        let (next, sel) = relinearize(&root).unwrap();
        assert_eq!(next, root);
        assert_eq!(sel.head, MathPosition::start());
        assert!(sel.is_collapsed());
        assert!(relinearize(&ast(r"\begin{pmatrix}1&2\\3&4\end{pmatrix}")).is_some());
    }

    #[test]
    fn copying_a_slot_takes_only_the_selected_characters_and_structures() {
        let root = ast(r"a+\frac{bc}{d}");
        let from = MathPosition::new(Vec::new(), 0);
        let to = MathPosition::new(Vec::new(), 1);
        let part = extract_selection(
            &root,
            &MathSelection {
                anchor: from.clone(),
                head: to,
            },
        )
        .unwrap();
        assert_eq!(latex_from_ast(&part).unwrap(), "a");
        let numerator = MathPosition::new(vec![MathStep::Child(2), MathStep::Numerator], 1);
        let selected = MathSelection {
            anchor: numerator.clone(),
            head: MathPosition::new(numerator.steps().to_vec(), 2),
        };
        let part = extract_selection(&root, &selected).unwrap();
        assert_eq!(latex_from_ast(&part).unwrap(), "c");
        let all = extract_selection(&root, &MathSelection::all(&root)).unwrap();
        assert_eq!(all, root);
        assert!(extract_selection(&root, &MathSelection::collapsed(from)).is_none());
    }

    #[test]
    fn pasting_a_formula_replaces_the_selection_and_splices_its_items() {
        let root = ast("a+bc");
        let from = MathPosition::new(Vec::new(), 1);
        let to = MathPosition::new(Vec::new(), 3);
        let fragment = ast(r"\frac{x}{y}");
        let (next, sel) = paste_ast(
            &root,
            &MathSelection {
                anchor: from,
                head: to,
            },
            &fragment,
        )
        .unwrap();
        assert_eq!(latex_from_ast(&next).unwrap(), r"a\frac{x}{y}c");
        assert_eq!(sel.head, MathPosition::new(Vec::new(), 2));
        let (spliced, sel) = paste_ast(
            &ast("a+c"),
            &MathSelection::collapsed(MathPosition::new(Vec::new(), 2)),
            &ast("x+1"),
        )
        .unwrap();
        assert_eq!(latex_from_ast(&spliced).unwrap(), "a+x+1c");
        assert_eq!(sel.head, MathPosition::new(Vec::new(), 5));
        round_trip(&spliced);
    }
}
