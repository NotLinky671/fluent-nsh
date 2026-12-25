//! Caret movement inside a formula.
//!
//! Left and Right follow the reading order of the structure, so every legal
//! position is reachable and the caret can never be trapped in a slot. Up and
//! Down are decided by the real caret geometry: a step must land on a band
//! that really sits above or below the current one, so a denominator gives way
//! to a numerator and a matrix row to the row under it. Anything this module
//! cannot move to returns `None`, which hands the key back to the editor.

use crate::math::ast::MathNode;

use super::commands::MathSelection;
use super::flow::{parent_item, reading_order};
use super::geometry::MathGeometry;
use super::position::{MathPosition, MathStep, item_units, slot_at, slot_items};

/// One movement the formula handles itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathMove {
    /// One position back in reading order.
    Left,
    /// One position on in reading order.
    Right,
    /// To the nearest legal position on a band above.
    Up,
    /// To the nearest legal position on a band below.
    Down,
    /// The start of the slot, then the start of the formula.
    Home,
    /// The end of the slot, then the end of the formula.
    End,
    /// The next slot in reading order.
    NextSlot,
    /// The previous slot in reading order.
    PreviousSlot,
    /// Out of the structure the caret stands in, after the whole structure.
    Leave,
}

/// How far apart two bands must be before one counts as above the other,
/// in ems of the formula size.
const BAND_GAP: f64 = 0.02;

/// The caret after `movement`, or `None` when the editor keeps the key.
pub fn step(
    geometry: &MathGeometry,
    root: &MathNode,
    selection: &MathSelection,
    movement: MathMove,
) -> Option<MathSelection> {
    // Any movement first collapses a selection the way the platform does:
    // Left to the start, Right to the end, everything else to the head.
    if !selection.is_collapsed() {
        let (from, to) = selection.ordered(root)?;
        let at = match movement {
            MathMove::Left => from,
            MathMove::Right => to,
            _ => selection.head.clone(),
        };
        return Some(MathSelection::collapsed(at));
    }
    let at = &selection.head;
    let target = match movement {
        MathMove::Left => horizontal(root, at, false),
        MathMove::Right => horizontal(root, at, true),
        MathMove::Up => vertical(geometry, at, true),
        MathMove::Down => vertical(geometry, at, false),
        MathMove::Home => home(geometry, at, false),
        MathMove::End => home(geometry, at, true),
        MathMove::NextSlot => next_slot(geometry, at, true),
        MathMove::PreviousSlot => next_slot(geometry, at, false),
        MathMove::Leave => leave(geometry, root, at),
    }?;
    Some(MathSelection::collapsed(target))
}

/// The selection with its head at `to` and its anchor kept, for Shift plus a
/// movement.
pub fn extend(selection: &MathSelection, to: MathPosition) -> MathSelection {
    MathSelection {
        anchor: selection.anchor.clone(),
        head: to,
    }
}

/// The same movement as [`step`], but extending the selection instead of
/// collapsing it.
pub fn extend_by(
    geometry: &MathGeometry,
    root: &MathNode,
    selection: &MathSelection,
    movement: MathMove,
) -> Option<MathSelection> {
    let at = &selection.head;
    let target = match movement {
        MathMove::Left => horizontal(root, at, false),
        MathMove::Right => horizontal(root, at, true),
        MathMove::Up => vertical(geometry, at, true),
        MathMove::Down => vertical(geometry, at, false),
        MathMove::Home => home(geometry, at, false),
        MathMove::End => home(geometry, at, true),
        MathMove::NextSlot => next_slot(geometry, at, true),
        MathMove::PreviousSlot => next_slot(geometry, at, false),
        MathMove::Leave => leave(geometry, root, at),
    }?;
    Some(extend(selection, target))
}

/// The position one step back or on in reading order.
pub fn horizontal(root: &MathNode, at: &MathPosition, forward: bool) -> Option<MathPosition> {
    let order = reading_order(root);
    let index = order.iter().position(|candidate| candidate == at)?;
    if forward {
        order.get(index + 1).cloned()
    } else if index == 0 {
        None
    } else {
        order.get(index - 1).cloned()
    }
}

/// The band of a caret stop in up coordinates: how far it reaches above the
/// formula baseline, and how far below.
fn band(geometry: &MathGeometry, index: usize) -> (f64, f64) {
    let stop = &geometry.stops()[index];
    let hi = stop.top;
    let lo = -stop.bottom;
    (hi, lo)
}

/// Whether the slot `prefix` contains the slot `steps`, itself included.
fn is_prefix(prefix: &[MathStep], steps: &[MathStep]) -> bool {
    prefix.len() <= steps.len() && steps[..prefix.len()] == *prefix
}

/// The nearest legal position on a band above or below, decided by the real
/// caret geometry.
///
/// A stop in a slot that contains the current one is only used when nothing
/// else is left, so a denominator gives way to its numerator rather than to
/// the whole fraction, and leaving the formula upward stays possible.
pub fn vertical(geometry: &MathGeometry, at: &MathPosition, up: bool) -> Option<MathPosition> {
    let current = geometry.caret(at)?;
    let (hi, lo) = (current.top, -current.bottom);
    let centre = (hi + lo) / 2.0;
    let size = current.size.max(1.0);
    let own = geometry.slot_of(at)?.steps.clone();
    let mut best: Option<(bool, f64, f64, MathPosition)> = None;
    for index in 0..geometry.stops().len() {
        let stop = &geometry.stops()[index];
        if stop.position == *at {
            continue;
        }
        let (sh, sl) = band(geometry, index);
        let stop_centre = (sh + sl) / 2.0;
        // The band must really lie on the side asked for: both of its edges
        // must be past both of the current ones, so a band that merely
        // overlaps the current line never moves the caret.
        let gap = BAND_GAP * size;
        let above = sl > lo + gap && sh > hi + gap;
        let below = sh < hi - gap && sl < lo - gap;
        if up && !above {
            continue;
        }
        if !up && !below {
            continue;
        }
        let Some(slot) = geometry
            .slot_of(&stop.position)
            .map(|slot| slot.steps.clone())
        else {
            continue;
        };
        let containing = is_prefix(&slot, &own) && slot.len() < own.len();
        let dx = (stop.x - current.x).abs();
        let dy = (stop_centre - centre).abs();
        let better = match best {
            None => true,
            Some((best_containing, best_score, _, _)) => {
                // A containing slot is always the worse choice; beyond that
                // the closest band that keeps the horizontal place wins.
                if containing != best_containing {
                    !containing
                } else {
                    let score = dx + dy * 0.25;
                    score < best_score - 0.001
                }
            }
        };
        if better {
            best = Some((containing, dx + dy * 0.25, dy, stop.position.clone()));
        }
    }
    best.map(|(_, _, _, position)| position)
}

/// The start or end of the slot, then of the whole formula, then `None` so the
/// editor can take the key to the start or end of the line.
pub fn home(geometry: &MathGeometry, at: &MathPosition, end: bool) -> Option<MathPosition> {
    let slot = geometry.slot_of(at)?;
    let first = slot.first_stop;
    let last = slot.first_stop + slot.stop_count.saturating_sub(1);
    let target = if end { last } else { first };
    if let Some(stop) = geometry.stop(target)
        && stop.position != *at
    {
        return Some(stop.position.clone());
    }
    let order = geometry.stops();
    let root_slot = geometry.slots().first()?;
    let root_target = if end {
        root_slot.first_stop + root_slot.stop_count.saturating_sub(1)
    } else {
        root_slot.first_stop
    };
    let stop = order.get(root_target)?;
    if stop.position == *at {
        return None;
    }
    Some(stop.position.clone())
}

/// The first position of the next or previous slot in reading order.
pub fn next_slot(
    geometry: &MathGeometry,
    at: &MathPosition,
    forward: bool,
) -> Option<MathPosition> {
    let own = geometry.slot_of(at)?.first_stop;
    let mut slots: Vec<usize> = geometry
        .slots()
        .iter()
        .map(|slot| slot.first_stop)
        .collect();
    slots.sort_unstable();
    let index = slots.iter().position(|first| *first == own)?;
    let target = if forward {
        slots.get(index + 1)
    } else if index == 0 {
        None
    } else {
        slots.get(index - 1)
    }?;
    geometry.stop(*target).map(|stop| stop.position.clone())
}

/// The position right after the item that holds the caret's slot, which is how
/// Escape leaves the active structure without losing what was typed in it.
pub fn leave(geometry: &MathGeometry, root: &MathNode, at: &MathPosition) -> Option<MathPosition> {
    let slot = geometry.slot_of(at)?;
    if slot.steps.is_empty() {
        // Already in the formula's own slot: nothing to leave, and the editor
        // takes the key to move out of the formula.
        return None;
    }
    let parent = parent_item(root, at)?;
    let items = slot_at(root, &parent.slot_steps)?;
    let units: usize = slot_items(items)
        .iter()
        .take(parent.index + 1)
        .map(item_units)
        .sum();
    Some(MathPosition::new(parent.slot_steps.clone(), units))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::ast_from_latex;
    use crate::math::expression::{MathDisplayMode, MathExpression};

    fn setup(source: &'static str) -> (MathNode, MathGeometry) {
        let ast = ast_from_latex(source).expect("the formula parses");
        let expression = MathExpression::new(source).display_mode(MathDisplayMode::Inline);
        let geometry = MathGeometry::of(&expression, 16.0).expect("the formula lays out");
        (ast, geometry)
    }

    fn caret_at(steps: &[MathStep], offset: usize) -> MathSelection {
        MathSelection::collapsed(MathPosition::new(steps.to_vec(), offset))
    }

    fn moved(
        root: &MathNode,
        geometry: &MathGeometry,
        selection: &MathSelection,
        movement: MathMove,
    ) -> MathPosition {
        step(geometry, root, selection, movement)
            .expect("the formula handles the movement")
            .head
    }

    #[test]
    fn right_and_left_walk_every_position_of_a_row() {
        let (root, geometry) = setup("a+b");
        let mut at = MathPosition::start();
        let mut seen = vec![at.clone()];
        while let Some(next) = step(
            &geometry,
            &root,
            &MathSelection::collapsed(at.clone()),
            MathMove::Right,
        ) {
            at = next.head;
            seen.push(at.clone());
        }
        assert_eq!(seen.len(), 4);
        for position in seen.iter().rev().skip(1) {
            at = moved(
                &root,
                &geometry,
                &MathSelection::collapsed(at),
                MathMove::Left,
            );
            assert_eq!(&at, position);
        }
        assert!(
            step(
                &geometry,
                &root,
                &MathSelection::collapsed(at),
                MathMove::Left
            )
            .is_none()
        );
    }

    #[test]
    fn a_fraction_is_entered_and_left_by_arrow_keys() {
        let (root, geometry) = setup("\\frac{a+b}{c+d}");
        let mut at = moved(
            &root,
            &geometry,
            &MathSelection::collapsed(MathPosition::start()),
            MathMove::Right,
        );
        assert!(at.steps().contains(&MathStep::Numerator));
        let end = loop {
            let next = moved(
                &root,
                &geometry,
                &MathSelection::collapsed(at.clone()),
                MathMove::Right,
            );
            if next.steps().contains(&MathStep::Denominator) {
                break next;
            }
            at = next;
        };
        assert_eq!(end.offset(), 0);
    }

    #[test]
    fn up_from_the_denominator_reaches_the_numerator() {
        let (root, geometry) = setup("\\frac{a+b}{c+d}");
        let up = moved(
            &root,
            &geometry,
            &caret_at(&[MathStep::Denominator], 1),
            MathMove::Up,
        );
        assert!(up.steps().contains(&MathStep::Numerator));
    }

    #[test]
    fn down_from_the_numerator_reaches_the_denominator() {
        let (root, geometry) = setup("\\frac{a+b}{c+d}");
        let down = moved(
            &root,
            &geometry,
            &caret_at(&[MathStep::Numerator], 1),
            MathMove::Down,
        );
        assert!(down.steps().contains(&MathStep::Denominator));
    }

    #[test]
    fn a_script_is_above_and_below_its_base() {
        let (root, geometry) = setup("x_i^2");
        let base = caret_at(&[MathStep::Base], 0);
        let up = moved(&root, &geometry, &base, MathMove::Up);
        assert!(up.steps().contains(&MathStep::Superscript));
        let down = moved(&root, &geometry, &base, MathMove::Down);
        assert!(down.steps().contains(&MathStep::Subscript));
        let back = moved(
            &root,
            &geometry,
            &caret_at(&[MathStep::Superscript], 0),
            MathMove::Down,
        );
        assert!(back.steps().contains(&MathStep::Base));
    }

    #[test]
    fn a_matrix_moves_between_cells_by_row() {
        let (root, geometry) = setup("\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}");
        let top = caret_at(&[MathStep::Cell { row: 0, column: 0 }], 0);
        let down = moved(&root, &geometry, &top, MathMove::Down);
        assert!(down.steps().contains(&MathStep::Cell { row: 1, column: 0 }));
        let back = moved(
            &root,
            &geometry,
            &caret_at(&[MathStep::Cell { row: 1, column: 0 }], 0),
            MathMove::Up,
        );
        assert!(back.steps().contains(&MathStep::Cell { row: 0, column: 0 }));
        // The top row has nothing above it inside the formula, so the editor
        // takes the key.
        assert!(step(&geometry, &root, &top, MathMove::Up).is_none());
    }

    #[test]
    fn home_and_end_stay_in_the_slot_first() {
        let (root, geometry) = setup("\\frac{a+b}{c+d}");
        let home = moved(
            &root,
            &geometry,
            &caret_at(&[MathStep::Numerator], 2),
            MathMove::Home,
        );
        assert_eq!(home, MathPosition::new(vec![MathStep::Numerator], 0));
        let twice = moved(
            &root,
            &geometry,
            &MathSelection::collapsed(home),
            MathMove::Home,
        );
        assert_eq!(twice, MathPosition::start());
        // End at the end of a slot moves on to the end of the formula, and End
        // there hands the key back to the editor.
        let end = moved(
            &root,
            &geometry,
            &caret_at(&[MathStep::Numerator], 3),
            MathMove::End,
        );
        assert_eq!(end, MathPosition::new(Vec::new(), 1));
        assert!(
            step(
                &geometry,
                &root,
                &MathSelection::collapsed(end),
                MathMove::End
            )
            .is_none()
        );
    }

    #[test]
    fn tab_reaches_every_slot_and_previous_slot_walks_back() {
        let (root, geometry) = setup("\\frac{a}{\\sqrt{b}}");
        let mut at = MathPosition::start();
        let mut slots = 1;
        while let Some(next) = step(
            &geometry,
            &root,
            &MathSelection::collapsed(at.clone()),
            MathMove::NextSlot,
        ) {
            at = next.head;
            slots += 1;
            assert!(slots < 20, "the slot walk must end");
        }
        assert_eq!(slots, 4);
        let mut back = 0;
        while let Some(previous) = step(
            &geometry,
            &root,
            &MathSelection::collapsed(at.clone()),
            MathMove::PreviousSlot,
        ) {
            at = previous.head;
            back += 1;
            assert!(back < 20);
        }
        assert_eq!(back, 3);
    }

    #[test]
    fn leaving_a_fraction_lands_after_the_whole_fraction() {
        let (root, geometry) = setup("a+\\frac{b}{c}+d");
        let out = moved(
            &root,
            &geometry,
            &caret_at(&[MathStep::Child(2), MathStep::Denominator], 1),
            MathMove::Leave,
        );
        assert_eq!(out, MathPosition::new(Vec::new(), 3));
        assert!(
            step(
                &geometry,
                &root,
                &MathSelection::collapsed(MathPosition::start()),
                MathMove::Leave
            )
            .is_none()
        );
    }

    #[test]
    fn escape_climbs_out_of_a_root_fraction_one_slot_at_a_time() {
        let (root, geometry) = setup("\\frac{a}{b}");
        for slot in [MathStep::Numerator, MathStep::Denominator] {
            let out = moved(&root, &geometry, &caret_at(&[slot], 1), MathMove::Leave);
            assert_eq!(out, MathPosition::new(Vec::new(), 1));
            assert!(
                step(
                    &geometry,
                    &root,
                    &MathSelection::collapsed(out),
                    MathMove::Leave
                )
                .is_none()
            );
        }
    }

    #[test]
    fn escape_leaves_a_nested_fraction_for_the_slot_that_holds_it() {
        let (root, geometry) = setup("\\frac{a+\\frac{b}{c}}{d}");
        let inside = caret_at(
            &[MathStep::Numerator, MathStep::Child(2), MathStep::Numerator],
            1,
        );
        let numerator = moved(&root, &geometry, &inside, MathMove::Leave);
        assert_eq!(numerator, MathPosition::new(vec![MathStep::Numerator], 3));
        let outer = moved(
            &root,
            &geometry,
            &MathSelection::collapsed(numerator),
            MathMove::Leave,
        );
        assert_eq!(outer, MathPosition::new(Vec::new(), 1));
        assert!(
            step(
                &geometry,
                &root,
                &MathSelection::collapsed(outer),
                MathMove::Leave
            )
            .is_none()
        );
    }

    #[test]
    fn an_arrow_collapses_a_selection_before_it_moves() {
        let (root, geometry) = setup("a+b");
        let selection = MathSelection {
            anchor: MathPosition::new(Vec::new(), 0),
            head: MathPosition::new(Vec::new(), 2),
        };
        let left = step(&geometry, &root, &selection, MathMove::Left).unwrap();
        assert_eq!(left.head, MathPosition::new(Vec::new(), 0));
        assert!(left.is_collapsed());
        let right = step(&geometry, &root, &selection, MathMove::Right).unwrap();
        assert_eq!(right.head, MathPosition::new(Vec::new(), 2));
    }

    #[test]
    fn shift_keeps_the_anchor_and_moves_the_head() {
        let (root, geometry) = setup("a+b");
        let selection = MathSelection::collapsed(MathPosition::new(Vec::new(), 1));
        let widened = extend_by(&geometry, &root, &selection, MathMove::Right).unwrap();
        assert_eq!(widened.anchor, MathPosition::new(Vec::new(), 1));
        assert_eq!(widened.head, MathPosition::new(Vec::new(), 2));
        let back = extend_by(&geometry, &root, &widened, MathMove::Left).unwrap();
        assert_eq!(back.anchor, MathPosition::new(Vec::new(), 1));
        assert_eq!(back.head, MathPosition::new(Vec::new(), 1));
    }

    #[test]
    fn every_position_of_a_deep_formula_can_be_reached_by_arrows() {
        let (root, geometry) = setup("\\frac{1}{1+\\frac{1}{x}}");
        let mut at = MathPosition::start();
        let mut seen = 1;
        while let Some(next) = step(
            &geometry,
            &root,
            &MathSelection::collapsed(at.clone()),
            MathMove::Right,
        ) {
            at = next.head;
            seen += 1;
            assert!(seen < 100, "the walk must end");
        }
        let order = reading_order(&root);
        assert_eq!(&at, order.last().unwrap());
        assert_eq!(seen, order.len());
    }
}
