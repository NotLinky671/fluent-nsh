//! Structured editing of a formula: where a caret can stand, what an edit
//! does to the structure, and the geometry that turns both into pixels.
//!
//! The editor works on the same [`MathNode`](crate::math::ast::MathNode)
//! structure the typesetter and the three formats use, so an edit made here
//! is a change of the formula itself, not of a picture of it. Nothing in
//! this module knows about NSH, a canvas or a theme: a session commits the
//! document, a node view draws, and both ask this module what to do.

pub mod commands;
pub mod flow;
pub mod geometry;
pub mod hit_test;
pub mod navigation;
pub mod position;

pub use self::commands::{
    DelimiterKind, MathSelection, StructureKind, WrapKind, classify_text, delete_backward,
    delete_forward, extract_selection, formula_source, insert_structure, insert_text,
    matrix_add_column, matrix_add_row, matrix_delete_column, matrix_delete_row, paste_ast,
    relinearize, script_base, split_at_unit, wrap_previous,
};
pub use self::flow::{
    ItemParent, is_legal, order_index, ordered_selection, parent_item, reading_order, slot_node,
};
pub use self::geometry::{MathCaretStop, MathGeometry, MathNodeBounds, MathRect, MathSlotGeometry};
pub use self::hit_test::{hit, nearest as nearest_hit, slot_at as hit_slot_at, stop_in_slot};
pub use self::navigation::{
    MathMove, extend, extend_by, home, horizontal, leave, next_slot, step, vertical,
};
pub use self::position::{
    MathPosition, MathStep, Resolved, caret_positions, child_at, is_leaf, item_units, leaf_text,
    normalize_position, resolve, slot_at, slot_items, slot_units, step_target, steps_into,
    units_of, validate_positions,
};

#[cfg(test)]
mod position_round_trip {
    use super::*;
    use crate::math::{MathNode, ast_from_latex};

    #[test]
    fn a_collapsed_row_loses_its_child_step() {
        // An edit builds a row around the structure it wrapped, while the
        // same formula read back from its source has no row of one item.
        let root = MathNode::Row(vec![ast_from_latex("x^{}").unwrap()]);
        let steps = vec![MathStep::Child(0), MathStep::Superscript];
        let position = MathPosition::new(steps, 0);
        let normalized = normalize_position(&root, &position).expect("the caret still exists");
        assert_eq!(normalized.steps(), &[MathStep::Superscript]);
        assert_eq!(normalized.offset(), 0);
        let reparsed = ast_from_latex("x^{}").unwrap();
        assert!(slot_at(&reparsed, normalized.steps()).is_some());
    }

    #[test]
    fn a_row_of_two_keeps_its_child_step() {
        let root = ast_from_latex("a+b").unwrap();
        let position = MathPosition::new(vec![MathStep::Child(1)], 0);
        let normalized = normalize_position(&root, &position).unwrap();
        assert_eq!(normalized.steps(), &[MathStep::Child(1)]);
    }

    #[test]
    fn a_position_that_does_not_exist_is_refused() {
        let root = ast_from_latex("x").unwrap();
        assert!(
            normalize_position(&root, &MathPosition::new(vec![MathStep::Child(3)], 0)).is_none()
        );
        assert!(normalize_position(&root, &MathPosition::new(Vec::new(), 4)).is_none());
    }
}
