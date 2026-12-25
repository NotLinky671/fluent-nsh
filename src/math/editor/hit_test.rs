//! Turning a pointer position into a place a caret can stand.
//!
//! The answer comes from the layout the formula was actually set in: a click
//! first picks the slot whose real box it fell inside, then the nearest caret
//! line of that slot. A click that misses every slot still lands on the
//! nearest caret, so pressing beside a formula never leaves the caret behind.

use super::geometry::{MathGeometry, MathSlotGeometry};
use super::position::MathPosition;

/// The caret position a point of the formula box falls on, in points from the
/// box's top left.
pub fn hit(geometry: &MathGeometry, x: f64, y: f64) -> Option<MathPosition> {
    match slot_at(geometry, x, y).and_then(|slot| stop_in_slot(geometry, slot, x, y)) {
        Some(position) => Some(position),
        None => geometry
            .nearest(x, y)
            .and_then(|index| geometry.stop(index))
            .map(|stop| stop.position.clone()),
    }
}

/// The slot a point falls inside, preferring the tightest one when slots
/// overlap: a click in a script stays in the script.
pub fn slot_at(geometry: &MathGeometry, x: f64, y: f64) -> Option<&MathSlotGeometry> {
    let baseline = geometry.baseline();
    let mut best: Option<(&MathSlotGeometry, f64)> = None;
    for slot in geometry.slots() {
        let rect = slot.hit_rect(baseline);
        if !rect.contains(x, y) {
            continue;
        }
        let owned = rect.width * rect.height;
        if best.is_none_or(|(_, area)| owned < area) {
            best = Some((slot, owned));
        }
    }
    best.map(|(slot, _)| slot)
}

/// The stop of `slot` nearest to a point, kept inside that slot so a click on
/// a script cannot pull the caret out of it.
pub fn stop_in_slot(
    geometry: &MathGeometry,
    slot: &MathSlotGeometry,
    x: f64,
    y: f64,
) -> Option<MathPosition> {
    let baseline = geometry.baseline();
    // Inside the slot the horizontal distance decides; the vertical distance
    // only breaks ties between the slot's first and last stop.
    let mut best: Option<(f64, &MathPosition)> = None;
    for index in slot.first_stop..slot.first_stop + slot.stop_count {
        let Some(stop) = geometry.stop(index) else {
            continue;
        };
        let up = baseline - y;
        let dy = if up <= stop.top && up >= -stop.bottom {
            0.0
        } else if up > stop.top {
            up - stop.top
        } else {
            -stop.bottom - up
        };
        let score = (x - stop.x).abs() + dy * 2.0;
        if best.is_none_or(|(best_score, _)| score < best_score) {
            best = Some((score, &stop.position));
        }
    }
    best.map(|(_, position)| position.clone())
}

/// The caret position for a click that fell on a part of the formula with no
/// slot of its own, such as the bar of a fraction: the nearest stop overall.
pub fn nearest(geometry: &MathGeometry, x: f64, y: f64) -> Option<MathPosition> {
    geometry
        .nearest(x, y)
        .and_then(|index| geometry.stop(index))
        .map(|stop| stop.position.clone())
}
