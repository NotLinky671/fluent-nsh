//! Where a caret can be inside a formula, and how a structure turns into
//! the flat sequence of positions a keyboard walks.
//!
//! A formula is a tree; a caret is a place in it. A position is a chain of
//! steps from the formula root down to a slot (a row of items: the formula
//! itself, a numerator, a radicand, a matrix cell), plus an offset inside
//! that slot counted in units. A leaf item (23, x, +) takes as many units as
//! it has characters; every structure takes one unit, so a caret stands
//! before or after a structure but never inside it as a unit: to be inside,
//! the chain takes a step into that structure's own slot.
//!
//! Nothing here knows about pixels, NSH or RaTeX: positions and edits are
//! testable on their own, and the geometry module adds the rectangles that
//! drawing and hit testing need.

use std::fmt;

use crate::math::ast::MathNode;
use crate::math::error::MathError;

/// How many steps a position chain may take before it is refused.
pub const MAX_POSITION_DEPTH: usize = 64;

/// One step from a slot into the item the next slot lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MathStep {
    /// Child index of a row.
    Child(usize),
    /// The numerator of a fraction.
    Numerator,
    /// The denominator of a fraction.
    Denominator,
    /// What a root is taken of.
    Radicand,
    /// The degree of a root.
    RootIndex,
    /// The base a script is set on.
    Base,
    /// The superscript of a base.
    Superscript,
    /// The subscript of a base.
    Subscript,
    /// What sits under a limit or accent.
    Under,
    /// What sits over a limit or accent.
    Over,
    /// One cell of a grid.
    Cell {
        /// The row, from the top.
        row: usize,
        /// The column, from the left.
        column: usize,
    },
}

/// A caret place: a slot, and how far into it the caret stands.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MathPosition {
    steps: Vec<MathStep>,
    offset: usize,
}

impl MathPosition {
    /// The caret at the very start of the formula.
    pub fn start() -> Self {
        Self {
            steps: Vec::new(),
            offset: 0,
        }
    }

    /// The caret at offset of the slot the steps name.
    pub fn new(steps: Vec<MathStep>, offset: usize) -> Self {
        Self { steps, offset }
    }

    /// The steps from the formula root to the slot.
    pub fn steps(&self) -> &[MathStep] {
        &self.steps
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    pub fn with_offset(&self, offset: usize) -> Self {
        Self {
            steps: self.steps.clone(),
            offset,
        }
    }

    pub fn into_slot(&self, step: MathStep) -> Self {
        let mut steps = self.steps.clone();
        steps.push(step);
        Self { steps, offset: 0 }
    }

    pub fn same_slot(&self, other: &Self) -> bool {
        self.steps == other.steps
    }

    pub fn slot<'a>(&self, root: &'a MathNode) -> Option<&'a MathNode> {
        slot_at(root, &self.steps)
    }
}

impl fmt::Display for MathPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}@{}", self.steps, self.offset)
    }
}
/// The node a step leads to from a slot item.
pub fn step_target(node: &MathNode, step: MathStep) -> Option<&MathNode> {
    match step {
        MathStep::Child(index) => match node {
            MathNode::Row(nodes) => nodes.get(index),
            MathNode::Delimited { body, .. } | MathNode::Style { body, .. } if index == 0 => {
                Some(body.as_ref())
            }
            _ => None,
        },
        MathStep::Numerator => match node {
            MathNode::Fraction { numerator, .. } => Some(numerator.as_ref()),
            _ => None,
        },
        MathStep::Denominator => match node {
            MathNode::Fraction { denominator, .. } => Some(denominator.as_ref()),
            _ => None,
        },
        MathStep::Radicand => match node {
            MathNode::Sqrt(body) => Some(body.as_ref()),
            MathNode::Root { body, .. } => Some(body.as_ref()),
            _ => None,
        },
        MathStep::RootIndex => match node {
            MathNode::Root { index, .. } => Some(index.as_ref()),
            _ => None,
        },
        MathStep::Base => match node {
            MathNode::Scripts { base, .. }
            | MathNode::UnderOver { base, .. }
            | MathNode::Accent { base, .. } => Some(base.as_ref()),
            _ => None,
        },
        MathStep::Superscript => match node {
            MathNode::Scripts { superscript, .. } => superscript.as_deref(),
            _ => None,
        },
        MathStep::Subscript => match node {
            MathNode::Scripts { subscript, .. } => subscript.as_deref(),
            _ => None,
        },
        MathStep::Under => match node {
            MathNode::UnderOver { under, .. } => under.as_deref(),
            _ => None,
        },
        MathStep::Over => match node {
            MathNode::UnderOver { over, .. } => over.as_deref(),
            _ => None,
        },
        MathStep::Cell { row, column } => match node {
            MathNode::Matrix { rows, .. } => rows.get(row)?.get(column),
            _ => None,
        },
    }
}

/// The slot the steps name in root.
pub fn slot_at<'a>(root: &'a MathNode, steps: &[MathStep]) -> Option<&'a MathNode> {
    let mut node = root;
    for step in steps {
        node = step_target(node, *step)?;
    }
    Some(node)
}

/// Rewrites a position for the AST a formula gets back from its source.
///
/// `MathNode::row` collapses a row of one item, so after a formula is saved
/// as LaTeX and read again the steps into that item lose their `Child(0)`
/// prefix. A position that only differed by such a prefix still names the
/// same caret; this returns the chain the parsed tree actually has, or
/// `None` when the position does not exist in `root`.
pub fn normalize_position(root: &MathNode, position: &MathPosition) -> Option<MathPosition> {
    let mut node = root;
    let mut steps = Vec::new();
    for step in position.steps() {
        match (node, step) {
            (MathNode::Row(items), MathStep::Child(index)) => {
                if items.len() == 1 && *index == 0 {
                    node = &items[0];
                } else {
                    node = items.get(*index)?;
                    steps.push(*step);
                }
            }
            _ => {
                node = step_target(node, *step)?;
                steps.push(*step);
            }
        }
    }
    if position.offset() > slot_units(node) {
        return None;
    }
    Some(MathPosition::new(steps, position.offset()))
}

/// The number of caret units in a run of text: one per visible character,
/// so a combining mark stays with the letter it belongs to.
pub fn units_of(text: &str) -> usize {
    text.chars().filter(|c| !is_combining(*c)).count()
}

/// Whether a character attaches to the one before it instead of standing on
/// its own.
pub fn is_combining(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20F0 | 0xFE20..=0xFE2F)
}
/// The index-th item of a slot.
pub fn child_at(node: &MathNode, index: usize) -> Option<&MathNode> {
    match node {
        MathNode::Row(nodes) => nodes.get(index),
        other if index == 0 => Some(other),
        _ => None,
    }
}

/// The items of a slot, seen as a row: a leaf or a structure is a row of
/// one, so every slot is edited the same way.
pub fn slot_items(node: &MathNode) -> &[MathNode] {
    node.as_row()
}

/// How many units an item takes in its slot: its characters for a leaf,
/// one for a structure.
pub fn item_units(node: &MathNode) -> usize {
    if is_leaf(node) {
        units_of(leaf_text(node))
    } else {
        1
    }
}

/// The characters a leaf item holds; empty for a structure.
pub fn leaf_text(node: &MathNode) -> &str {
    match node {
        MathNode::Number(text)
        | MathNode::Identifier(text)
        | MathNode::Operator(text)
        | MathNode::Text(text)
        | MathNode::Function(text) => text.as_str(),
        _ => "",
    }
}

/// Whether an item is a leaf that holds characters.
pub fn is_leaf(node: &MathNode) -> bool {
    matches!(
        node,
        MathNode::Number(_)
            | MathNode::Identifier(_)
            | MathNode::Operator(_)
            | MathNode::Text(_)
            | MathNode::Function(_)
            | MathNode::Space(_)
    )
}

/// How many units a slot holds; an empty structure holds none, and its one
/// caret stands at offset zero.
pub fn slot_units(node: &MathNode) -> usize {
    slot_items(node).iter().map(item_units).sum()
}
/// A slot resolved to the item under the caret, and how far into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The item the caret is in or beside.
    pub index: usize,
    /// How far into that item; zero when the caret is at its start.
    pub inner: usize,
}

/// Resolves a position inside root to the item it stands in.
pub fn resolve(root: &MathNode, position: &MathPosition) -> Option<Resolved> {
    let slot = position.slot(root)?;
    let items = slot_items(slot);
    let mut offset = position.offset();
    for (index, item) in items.iter().enumerate() {
        let units = item_units(item);
        if offset <= units {
            return Some(Resolved {
                index,
                inner: offset,
            });
        }
        offset -= units;
    }
    Some(Resolved {
        index: items.len(),
        inner: 0,
    })
}

/// Every caret position inside root, in the order Left and Right walk
/// them: units of the slot, then each structure's own slots in reading
/// order.
pub fn caret_positions(root: &MathNode) -> Vec<MathPosition> {
    let mut out = Vec::new();
    collect_positions(root, &mut Vec::new(), &mut out, 0);
    if out.is_empty() {
        out.push(MathPosition::start());
    }
    out
}

fn collect_positions(
    node: &MathNode,
    steps: &mut Vec<MathStep>,
    out: &mut Vec<MathPosition>,
    depth: usize,
) {
    if depth > MAX_POSITION_DEPTH {
        return;
    }
    let items = slot_items(node);
    let total = slot_units(node);
    for offset in 0..=total {
        out.push(MathPosition::new(steps.clone(), offset));
    }
    // Entering an item of a row takes a Child step; a slot that is not a row
    // holds exactly its own node, so its steps apply to it directly.
    let in_row = matches!(node, MathNode::Row(_));
    for (index, item) in items.iter().enumerate() {
        if in_row {
            steps.push(MathStep::Child(index));
        }
        for step in steps_into(item) {
            if let Some(child) = step_target(item, step) {
                steps.push(step);
                collect_positions(child, steps, out, depth + 1);
                steps.pop();
            }
        }
        if in_row {
            steps.pop();
        }
    }
}

/// Whether an item is the bar `\overline` or `\underline` draws: a rule the
/// typesetter makes out of a mark, which a caret cannot stand in.
fn is_rule_mark(node: &MathNode) -> bool {
    matches!(node, MathNode::Operator(text) if text == "\u{203E}" || text == "\u{02CD}")
}

/// The steps into the slots of a structure, in reading order.
pub fn steps_into(node: &MathNode) -> Vec<MathStep> {
    match node {
        MathNode::Fraction { .. } => vec![MathStep::Numerator, MathStep::Denominator],
        MathNode::Sqrt(_) => vec![MathStep::Radicand],
        MathNode::Root { .. } => vec![MathStep::RootIndex, MathStep::Radicand],
        MathNode::Scripts {
            subscript,
            superscript,
            ..
        } => {
            let mut steps = vec![MathStep::Base];
            if subscript.is_some() {
                steps.push(MathStep::Subscript);
            }
            if superscript.is_some() {
                steps.push(MathStep::Superscript);
            }
            steps
        }
        MathNode::UnderOver {
            base: _,
            under,
            over,
            accent_over,
            accent_under,
        } => {
            let mut steps = vec![MathStep::Base];
            // A bar set by `\overline` is a rule the typesetter draws, not
            // something a caret can stand in, so it is not a slot.
            if under.as_deref().is_some_and(|item| !is_rule_mark(item)) {
                steps.push(MathStep::Under);
            }
            if over.as_deref().is_some_and(|item| !is_rule_mark(item)) {
                steps.push(MathStep::Over);
            }
            let _ = (accent_over, accent_under);
            steps
        }
        MathNode::Accent { .. } => vec![MathStep::Base],
        // A fence and a style wrap their body rather than holding slots;
        // index zero is the body, as in the Child step.
        MathNode::Delimited { .. } | MathNode::Style { .. } => vec![MathStep::Child(0)],
        MathNode::Matrix { rows, .. } => {
            let mut steps = Vec::new();
            for (row, cells) in rows.iter().enumerate() {
                for column in 0..cells.len() {
                    steps.push(MathStep::Cell { row, column });
                }
            }
            steps
        }
        _ => Vec::new(),
    }
}

/// Checks that every position still reads in root.
pub fn validate_positions(root: &MathNode, positions: &[MathPosition]) -> Result<(), MathError> {
    for position in positions {
        let Some(slot) = position.slot(root) else {
            return Err(MathError::Layout(format!(
                "the position {position} is not in the formula"
            )));
        };
        if position.offset() > slot_units(slot) {
            return Err(MathError::Layout(format!(
                "the position {position} is past the end of its slot"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::latex::ast_from_latex;

    fn ast(source: &str) -> MathNode {
        ast_from_latex(source).unwrap_or_else(|error| panic!("{source}: {error}"))
    }

    #[test]
    fn a_leaf_takes_its_characters_as_units() {
        let root = ast("12");
        assert_eq!(slot_units(&root), 2);
        let position = MathPosition::new(Vec::new(), 1);
        assert_eq!(resolve(&root, &position).unwrap().inner, 1);
        assert_eq!(position.slot(&root), Some(&root));
    }

    #[test]
    fn steps_reach_the_numerator_and_the_denominator() {
        let root = ast(r"\frac{a+b}{c+d}");
        let numerator = MathPosition::new(vec![MathStep::Numerator], 1);
        let slot = numerator.slot(&root).expect("the numerator");
        assert_eq!(slot_units(slot), 3);
        assert_eq!(resolve(&root, &numerator).unwrap().inner, 1);
        let denominator = MathPosition::new(vec![MathStep::Denominator], 3);
        assert!(denominator.slot(&root).is_some());
        let not_a_step = MathPosition::new(vec![MathStep::Radicand], 0);
        assert!(not_a_step.slot(&root).is_none());
    }

    #[test]
    fn the_walk_covers_every_slot() {
        let root = ast(r"\frac{x^2+1}{y}");
        let positions = caret_positions(&root);
        validate_positions(&root, &positions).unwrap();
        assert!(positions.len() > 8);
        assert_eq!(positions.first(), Some(&MathPosition::start()));
        let numerator = MathPosition::new(vec![MathStep::Numerator], 0);
        let denominator = MathPosition::new(vec![MathStep::Denominator], 0);
        assert!(positions.contains(&numerator));
        assert!(positions.contains(&denominator));
        let superscript = MathPosition::new(
            vec![
                MathStep::Numerator,
                MathStep::Child(0),
                MathStep::Superscript,
            ],
            0,
        );
        assert!(positions.contains(&superscript));
    }

    #[test]
    fn a_matrix_reaches_every_cell() {
        let root = ast(r"\begin{pmatrix}a&b\\c&d\end{pmatrix}");
        let positions = caret_positions(&root);
        for row in 0..2 {
            for column in 0..2 {
                let cell = MathStep::Cell { row, column };
                assert!(
                    positions.iter().any(|p| p.steps().last() == Some(&cell)),
                    "cell {row},{column}"
                );
            }
        }
    }

    #[test]
    fn an_empty_structure_still_has_a_caret() {
        let root = ast(r"\frac{}{}");
        let positions = caret_positions(&root);
        validate_positions(&root, &positions).unwrap();
        let numerator = MathPosition::new(vec![MathStep::Numerator], 0);
        let denominator = MathPosition::new(vec![MathStep::Denominator], 0);
        assert!(positions.contains(&numerator));
        assert!(positions.contains(&denominator));
        assert_eq!(slot_units(numerator.slot(&root).unwrap()), 0);
    }

    #[test]
    fn a_position_outside_the_formula_is_refused() {
        let root = ast("x");
        let stray = MathPosition::new(vec![MathStep::Child(4)], 0);
        assert!(stray.slot(&root).is_none());
        assert!(validate_positions(&root, &[MathPosition::new(Vec::new(), 9)]).is_err());
    }

    #[test]
    fn a_combining_mark_stays_with_its_letter() {
        assert_eq!(units_of("e\u{0301}"), 1);
        assert_eq!(units_of("\u{03B1}\u{03B2}"), 2);
        assert_eq!(units_of("\u{1D400}\u{1D401}"), 2);
    }
}
