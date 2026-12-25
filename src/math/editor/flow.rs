//! Reading order of a formula's caret positions and where an item sits.
//!
//! [`caret_positions`](super::position::caret_positions) lists every legal
//! caret position grouped by slot: a slot's own boundaries first, then the
//! positions inside its structures. Left and Right walk the formula in the
//! order a person reads it, and a selection needs that order to know its
//! start from its end. The geometry module keeps its own traversal because it
//! also needs the boxes; this module is the structural answer.

use crate::math::ast::MathNode;

use super::position::{
    MathPosition, MathStep, is_leaf, item_units, slot_at, slot_items, step_target, steps_into,
};

/// Where an item sits in the slot that contains it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemParent {
    /// The steps of the containing slot.
    pub slot_steps: Vec<MathStep>,
    /// The item's index in that slot's items.
    pub index: usize,
    /// The slot offset at which the item starts, in caret units.
    pub offset: usize,
}

/// Every legal caret position of `root` in reading order: slot boundaries
/// alternate with the positions inside the structures between them.
pub fn reading_order(root: &MathNode) -> Vec<MathPosition> {
    let mut out = Vec::new();
    let mut steps = Vec::new();
    walk_slot(root, &mut steps, &mut out);
    out
}

fn walk_slot(slot: &MathNode, steps: &mut Vec<MathStep>, out: &mut Vec<MathPosition>) {
    let items = slot_items(slot);
    let is_row = matches!(slot, MathNode::Row(_));
    let mut offset = 0usize;
    for (index, item) in items.iter().enumerate() {
        if is_leaf(item) {
            let units = item_units(item);
            for unit in 0..units {
                out.push(MathPosition::new(steps.clone(), offset + unit));
            }
            offset += units;
        } else {
            out.push(MathPosition::new(steps.clone(), offset));
            // A row gives each item its own `Child(index)` step; a slot that
            // is a leaf has no children to descend into.
            if is_row {
                steps.push(MathStep::Child(index));
                for step in steps_into(item) {
                    if let Some(child) = step_target(item, step) {
                        steps.push(step);
                        walk_slot(child, steps, out);
                        steps.pop();
                    }
                }
                steps.pop();
            } else {
                for step in steps_into(item) {
                    if let Some(child) = step_target(item, step) {
                        steps.push(step);
                        walk_slot(child, steps, out);
                        steps.pop();
                    }
                }
            }
            offset += item_units(item);
        }
    }
    out.push(MathPosition::new(steps.clone(), offset));
}

/// The reading-order index of `position`, when it is a legal position.
pub fn order_index(root: &MathNode, position: &MathPosition) -> Option<usize> {
    reading_order(root)
        .iter()
        .position(|candidate| candidate == position)
}

/// The item containing the slot `position` stands in, or `None` when the
/// position is in the formula's own root slot.
pub fn parent_item(root: &MathNode, position: &MathPosition) -> Option<ItemParent> {
    let mut node = root;
    let mut prefix: Vec<MathStep> = Vec::new();
    // A root that is one structure (`\frac{a}{b}` rather than `a+\frac{b}{c}`)
    // is not wrapped in a `Row`, so no `Child(0)` step announces it. It still
    // sits at index zero of the formula's own slot, and leaving one of its
    // slots has to land after the whole structure.
    let mut anchor: Option<ItemParent> = if matches!(root, MathNode::Row(_)) {
        None
    } else {
        Some(ItemParent {
            slot_steps: Vec::new(),
            index: 0,
            offset: 0,
        })
    };
    let steps = position.steps();
    for (index, step) in steps.iter().enumerate() {
        match node {
            MathNode::Row(items) => {
                let MathStep::Child(child) = step else {
                    return None;
                };
                let item = items.get(*child)?;
                let start: usize = items[..*child].iter().map(item_units).sum();
                if index + 1 < steps.len() {
                    anchor = Some(ItemParent {
                        slot_steps: prefix.clone(),
                        index: *child,
                        offset: start,
                    });
                }
                prefix.push(*step);
                node = item;
            }
            other => {
                let child = step_target(other, *step)?;
                prefix.push(*step);
                node = child;
            }
        }
    }
    // A position in the root slot with no steps has no containing item.
    if steps.is_empty() { None } else { anchor }
}

/// The ordered pair `(from, to)` of a selection, `None` when either end is
/// not a position of the formula.
pub fn ordered_selection(
    root: &MathNode,
    anchor: &MathPosition,
    head: &MathPosition,
) -> Option<(MathPosition, MathPosition)> {
    let order = reading_order(root);
    let a = order.iter().position(|p| p == anchor)?;
    let h = order.iter().position(|p| p == head)?;
    if a <= h {
        Some((anchor.clone(), head.clone()))
    } else {
        Some((head.clone(), anchor.clone()))
    }
}

/// The slot node a caret position stands in.
pub fn slot_node<'a>(root: &'a MathNode, position: &MathPosition) -> Option<&'a MathNode> {
    slot_at(root, position.steps())
}

/// Checks a position against `root` and its reading order.
pub fn is_legal(root: &MathNode, position: &MathPosition) -> bool {
    order_index(root, position).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::ast_from_latex;

    fn order(source: &str) -> Vec<String> {
        let ast = ast_from_latex(source).unwrap();
        reading_order(&ast).iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn a_row_reads_left_to_right() {
        assert_eq!(order("a+b"), vec!["[]@0", "[]@1", "[]@2", "[]@3"]);
    }

    #[test]
    fn a_fraction_reads_its_numerator_before_its_denominator() {
        let list = order(r"\frac{a+b}{c+d}");
        assert_eq!(list.first().map(String::as_str), Some("[]@0"));
        assert_eq!(list.last().map(String::as_str), Some("[]@1"));
        let numerator = list
            .iter()
            .position(|p| p.contains("Numerator]@0"))
            .unwrap();
        let denominator = list
            .iter()
            .position(|p| p.contains("Denominator]@0"))
            .unwrap();
        assert!(numerator < denominator);
        assert_eq!(list.len(), 2 + 4 + 4);
    }

    #[test]
    fn scripts_read_base_then_subscript_then_superscript() {
        let list = order("x_i^2");
        let base = list.iter().position(|p| p.contains("Base]@0")).unwrap();
        let sub = list
            .iter()
            .position(|p| p.contains("Subscript]@0"))
            .unwrap();
        let sup = list
            .iter()
            .position(|p| p.contains("Superscript]@0"))
            .unwrap();
        assert!(base < sub && sub < sup);
        assert_eq!(list.last().map(String::as_str), Some("[]@1"));
    }

    #[test]
    fn an_empty_formula_has_one_position() {
        let empty = MathNode::Row(Vec::new());
        let list = reading_order(&empty);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0], MathPosition::start());
    }

    #[test]
    fn matrices_read_row_by_row() {
        let list = order(r"\begin{pmatrix}a&b\\c&d\end{pmatrix}");
        let idx = |cell: &str| list.iter().position(|p| p.contains(cell)).unwrap();
        assert!(idx("Cell { row: 0, column: 0 }") < idx("Cell { row: 0, column: 1 }"));
        assert!(idx("Cell { row: 0, column: 1 }") < idx("Cell { row: 1, column: 0 }"));
        assert!(idx("Cell { row: 1, column: 0 }") < idx("Cell { row: 1, column: 1 }"));
    }

    #[test]
    fn a_frac_position_knows_the_item_that_contains_it() {
        let ast = ast_from_latex(r"a+\frac{b}{c}").unwrap();
        let list = reading_order(&ast);
        let inside = list
            .iter()
            .find(|p| p.steps().contains(&MathStep::Numerator))
            .unwrap();
        let parent = parent_item(&ast, inside).expect("inside the fraction");
        assert_eq!(parent.slot_steps, Vec::new());
        assert_eq!(parent.index, 2);
        assert_eq!(parent.offset, 2);
        let root_start = MathPosition::start();
        assert!(parent_item(&ast, &root_start).is_none());
    }

    #[test]
    fn a_selection_is_ordered_by_reading_order() {
        let ast = ast_from_latex(r"\frac{a}{b}").unwrap();
        let list = reading_order(&ast);
        let (from, to) =
            ordered_selection(&ast, list.last().unwrap(), list.first().unwrap()).unwrap();
        assert_eq!(&from, list.first().unwrap());
        assert_eq!(&to, list.last().unwrap());
    }
}
