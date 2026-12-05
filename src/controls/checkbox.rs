//! The WinUI `CheckBox` mark: a 20 DIP box, its twelve visual states and the
//! `AnimatedAcceptVisualSource` check trajectory. NSH owns the checked value and
//! activation; this module only draws.

use std::collections::VecDeque;

use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::theme::{FluentTheme, Palette};

/// The pointer's place in WinUI's `CombinedStates`, modulo the three checked
/// values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Pointer {
    Rest,
    Hover,
    Pressed,
}

/// A checkbox's controlled value. Activating a mixed box requests Checked.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CheckboxState {
    #[default]
    Unchecked,
    Checked,
    Mixed,
}

/// `CheckBoxSize`: the mark's box, and the space the check's ink is measured in.
pub(super) const MARK_SIZE: f32 = 20.0;
/// The state group the mark's box listens to for hover and press.
pub(super) const GROUP: &str = "fluent-checkbox";
/// The radius `CheckBox_themeresources.xaml` takes from `ControlCornerRadius`.
const MARK_RADIUS: f32 = 4.0;
/// The glyph's stroke in the mark's DIP space: the composition strokes 4 units
/// in 48, the sprite scales 0.7 and the precomposed layer 1.05.
const CHECK_STROKE: f32 = 4.0 * 0.7 * 1.05 * (MARK_SIZE / 48.0);

/// One straight run of the check's ink, placed in the mark's DIP space.
#[derive(Clone, Copy, Debug)]
struct Bar {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    /// Degrees, clockwise, in the mark's y-down space.
    rotation: f32,
    /// Where this run starts along the whole check, in 0..=1.
    start: f32,
    /// This run's share of the whole check's length.
    share: f32,
}

impl Bar {
    const fn end(self) -> f32 {
        self.start + self.share
    }
}

/// The short arm, from the check's first corner to its vertex.
const FIRST_ARM: Bar = Bar {
    left: 4.095_9,
    top: 11.512_5,
    width: 5.630_5,
    height: CHECK_STROKE,
    rotation: 45.0,
    start: 0.0,
    share: 0.332_384,
};

/// The long arm, from the vertex to the check's tip.
const SECOND_ARM: Bar = Bar {
    left: 6.545_9,
    top: 9.927_2,
    width: 10.073_8,
    height: CHECK_STROKE,
    rotation: -45.26,
    start: 0.332_384,
    share: 1.0 - 0.332_384,
};

/// The indeterminate glyph: the composition's dash with its round caps.
const INDETERMINATE: Bar = Bar {
    left: 5.789_1,
    top: 9.911_7,
    width: 8.460_2,
    height: CHECK_STROKE,
    rotation: 0.0,
    start: 0.0,
    share: 1.0,
};

/// The composition runs at 60 fps; marker frames convert to milliseconds.
const FRAME_MS: f32 = 1000.0 / 60.0;
/// `NormalOffToNormalOn`, frames 15..34: the accent check draws.
const DRAW_FRAMES: f32 = 19.0;
/// `NormalOnToNormalOff`, frames 0..4: the accent check erases.
const ERASE_FRAMES: f32 = 4.0;
/// The Lottie cubic-bezier (0.55, 0, 0, 1) of the draw.
const DRAW_EASE: Easing = Easing::Bezier(0.55, 0.0, 0.0, 1.0);
/// The Lottie cubic-bezier (0.167, 0.167, 0.833, 0.833) of the erase.
const ERASE_EASE: Easing = Easing::Bezier(0.167, 0.167, 0.833, 0.833);
/// WinUI's `QueueOne` keeps four one-shot transitions queued.
const QUEUE_LENGTH: usize = 4;

/// One authored segment of the accept animation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Segment {
    from: CheckboxState,
    to: CheckboxState,
}

/// The ink's scale before and after a segment, and the marker that drives it.
struct Plan {
    /// Ink anchored at the check's first corner, growing toward the tip.
    corner: (f32, f32),
    /// Ink anchored at the check's tip, leaving the corner exposed.
    tip: (f32, f32),
    frames: f32,
}

/// The composition restarts every marker from the pose it authored, so a
/// transition redraws from empty or from the full check rather than continuing
/// from wherever an interrupted segment stopped.
fn plan(Segment { from, to }: Segment) -> Plan {
    match (from, to) {
        // `NormalOffToNormalOn`: the corner-anchored ink draws, the tip-anchored
        // copy stays hidden so the check is painted once.
        (CheckboxState::Unchecked, CheckboxState::Checked) => Plan {
            corner: (0.0, 1.0),
            tip: (0.0, 0.0),
            frames: DRAW_FRAMES,
        },
        // `NormalOnToNormalOff`: the corner copy vanishes in the same frame and
        // the tip-anchored ink is erased toward the tip.
        (CheckboxState::Checked, CheckboxState::Unchecked) => Plan {
            corner: (0.0, 0.0),
            tip: (1.0, 0.0),
            frames: ERASE_FRAMES,
        },
        // The mixed mark is a static composition layer and the check has no
        // authored segment out of it: every other transition swaps.
        (_, _) => {
            let (corner, tip) = ink_at_rest(to);
            Plan {
                corner: (corner, corner),
                tip: (tip, tip),
                frames: 0.0,
            }
        }
    }
}

#[derive(Default)]
struct Transitions {
    /// The last state asked for; the drawing is one request behind while a
    /// segment plays.
    requested: Option<CheckboxState>,
    running: bool,
    generation: u64,
    pending: VecDeque<Segment>,
}

impl Transitions {
    fn push(&mut self, to: CheckboxState) -> Option<Segment> {
        if self.requested == Some(to) {
            return None;
        }
        let from = self.requested.unwrap_or(to);
        self.requested = Some(to);
        if !self.running {
            return Some(Segment { from, to });
        }
        // QueueOne finishes the active segment before the next one starts. At
        // capacity it starts the oldest queued segment without waiting.
        let next = (self.pending.len() == QUEUE_LENGTH)
            .then(|| self.pending.pop_front().expect("full checkbox queue"));
        self.pending.push_back(Segment { from, to });
        next
    }
}

/// The check's two ink tracks and their segment queue.
#[derive(Clone, Copy)]
pub(super) struct CheckboxMotion {
    corner: AnimatedValue,
    tip: AnimatedValue,
    corner_arms: [AnimatedNode; 2],
    tip_arms: [AnimatedNode; 2],
    transitions: Stored<Transitions>,
    owner: Owner,
    theme: FluentTheme,
}

fn ink_at_rest(state: CheckboxState) -> (f32, f32) {
    match state {
        CheckboxState::Checked => (1.0, 1.0),
        CheckboxState::Unchecked | CheckboxState::Mixed => (0.0, 0.0),
    }
}

/// The ink anchored at the arms' corners, grown by `TrimEnd`.
fn corner_arms(value: AnimatedValue) -> [AnimatedNode; 2] {
    let split = FIRST_ARM.end();
    [
        value.interpolate(&[0.0, split, 1.0], &[0.0, 1.0, 1.0]),
        value.interpolate(&[0.0, split, 1.0], &[0.0, 0.0, 1.0]),
    ]
}

/// The ink anchored at the check's tip, erased toward it by `TrimStart`.
fn tip_arms(value: AnimatedValue) -> [AnimatedNode; 2] {
    let split = 1.0 - FIRST_ARM.end();
    [
        value.interpolate(&[0.0, split, 1.0], &[0.0, 0.0, 1.0]),
        value.interpolate(&[0.0, split, 1.0], &[0.0, 1.0, 1.0]),
    ]
}

impl CheckboxMotion {
    pub(super) fn new(theme: FluentTheme, state: Prop<CheckboxState>) -> Self {
        let initial = state.get_untracked();
        let (corner, tip) = ink_at_rest(initial);
        let corner = animated_value(corner);
        let tip = animated_value(tip);
        let motion = Self {
            corner,
            tip,
            corner_arms: corner_arms(corner),
            tip_arms: tip_arms(tip),
            transitions: stored(Transitions {
                requested: Some(initial),
                ..Transitions::default()
            }),
            owner: Owner::current(),
            theme,
        };
        effect(move || motion.update(state.get()));
        motion
    }

    fn update(self, state: CheckboxState) {
        if self.theme.reduced_motion() {
            let changed = self.transitions.with(|transitions| {
                let changed = transitions.running || transitions.requested != Some(state);
                transitions.generation = transitions.generation.wrapping_add(1);
                transitions.running = false;
                transitions.requested = Some(state);
                transitions.pending.clear();
                changed
            });
            if changed {
                let (corner, tip) = ink_at_rest(state);
                self.corner.stop();
                self.tip.stop();
                self.corner.set(corner);
                self.tip.set(tip);
            }
            return;
        }
        if let Some(segment) = self.transitions.with(|transitions| transitions.push(state)) {
            self.play(segment);
        }
    }

    fn play(self, segment: Segment) {
        let id = self.transitions.with(|transitions| {
            transitions.running = true;
            transitions.generation = transitions.generation.wrapping_add(1);
            transitions.generation
        });
        let plan = plan(segment);
        self.corner.stop();
        self.tip.stop();
        self.corner.set(plan.corner.0);
        self.tip.set(plan.tip.0);
        let drawing = (plan.corner.1 != plan.corner.0).then(|| {
            self.corner.keyframes(
                [
                    Keyframe::at(0.0, plan.corner.0).ease(DRAW_EASE),
                    Keyframe::at(1.0, plan.corner.1),
                ],
                KeyframeTiming::new(plan.frames * FRAME_MS).easing(Easing::Linear),
            )
        });
        let erasing = (plan.tip.1 != plan.tip.0).then(|| {
            self.tip.keyframes(
                [
                    Keyframe::at(0.0, plan.tip.0).ease(ERASE_EASE),
                    Keyframe::at(1.0, plan.tip.1),
                ],
                KeyframeTiming::new(plan.frames * FRAME_MS).easing(Easing::Linear),
            )
        });
        if drawing.is_none() && erasing.is_none() {
            self.finish(id);
            return;
        }
        // Keep the continuation with the component: a new request reruns the
        // state effect, which would cancel a task owned by it.
        self.owner.run(|| {
            spawn(async move {
                let drawn = async move {
                    match drawing {
                        Some(end) => end.await,
                        None => true,
                    }
                };
                let erased = async move {
                    match erasing {
                        Some(end) => end.await,
                        None => true,
                    }
                };
                if !drawn.await || !erased.await {
                    return;
                }
                self.finish(id);
            })
        });
    }

    fn finish(self, id: u64) {
        let Some(next) = self.transitions.with(|transitions| {
            if id != transitions.generation {
                return None;
            }
            transitions.running = false;
            Some(transitions.pending.pop_front())
        }) else {
            return;
        };
        if let Some(next) = next {
            self.play(next);
        }
    }
}

/// The box and the check for one checked value and disabled flag; the rest of
/// the twelve states come from the row's group.
pub(super) fn indicator(
    palette: Palette,
    motion: CheckboxMotion,
    state: Prop<CheckboxState>,
    disabled: Prop<bool>,
) -> impl IntoElement {
    let ink = move |pointer: Pointer| glyph_ink(palette, state.get(), pointer, disabled.get());
    let corner_arms = motion.corner_arms;
    let tip_arms = motion.tip_arms;
    let indeterminate_hover = move |style: StyleRefinement| {
        style.bg(if palette.high_contrast {
            palette.action
        } else {
            palette.on_accent
        })
    };
    let indeterminate_pressed = move |style: StyleRefinement| {
        style.bg(if palette.high_contrast {
            palette.action_text
        } else {
            palette.on_accent_pressed
        })
    };
    view()
        .size(px(MARK_SIZE))
        .relative()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(mark_layer(
            palette,
            CheckboxState::Unchecked,
            false,
            move || !disabled.get() && state.get() == CheckboxState::Unchecked,
        ))
        .child(mark_layer(
            palette,
            CheckboxState::Checked,
            false,
            move || !disabled.get() && state.get() == CheckboxState::Checked,
        ))
        .child(mark_layer(
            palette,
            CheckboxState::Mixed,
            false,
            move || !disabled.get() && state.get() == CheckboxState::Mixed,
        ))
        .child(mark_layer(
            palette,
            CheckboxState::Unchecked,
            true,
            move || disabled.get() && state.get() == CheckboxState::Unchecked,
        ))
        .child(mark_layer(
            palette,
            CheckboxState::Checked,
            true,
            move || disabled.get() && state.get() == CheckboxState::Checked,
        ))
        .child(mark_layer(palette, CheckboxState::Mixed, true, move || {
            disabled.get() && state.get() == CheckboxState::Mixed
        }))
        .child(bar(FIRST_ARM, ink, corner_arms[0], true))
        .child(bar(FIRST_ARM, ink, tip_arms[0], false))
        .child(bar(SECOND_ARM, ink, corner_arms[1], true))
        .child(bar(SECOND_ARM, ink, tip_arms[1], false))
        .child(
            view()
                .absolute()
                .left(px(INDETERMINATE.left))
                .top(px(INDETERMINATE.top))
                .w(px(INDETERMINATE.width))
                .h(px(INDETERMINATE.height))
                .rounded_full()
                .bg(move || ink(Pointer::Rest))
                .group_hover_named(GROUP, indeterminate_hover)
                .group_active_named(GROUP, indeterminate_pressed)
                .opacity(move || {
                    if state.get() == CheckboxState::Mixed {
                        1.0_f32
                    } else {
                        0.0_f32
                    }
                }),
        )
}

/// One of the box's twelve states, as a layer that only the right cell shows.
fn mark_layer(
    palette: Palette,
    cell: CheckboxState,
    cell_disabled: bool,
    visible: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    let resting = skin(palette, cell, Pointer::Rest, cell_disabled);
    let mut layer = view()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .w(px(MARK_SIZE))
        .h(px(MARK_SIZE))
        .rounded(px(MARK_RADIUS))
        .border_1()
        .bg(resting.fill)
        .border_color(resting.stroke)
        .opacity(move || if visible() { 1.0_f32 } else { 0.0_f32 });
    if !cell_disabled {
        let hovered = skin(palette, cell, Pointer::Hover, cell_disabled);
        let pressed = skin(palette, cell, Pointer::Pressed, cell_disabled);
        layer = layer
            .group_hover_named(GROUP, move |style: StyleRefinement| {
                style.bg(hovered.fill).border_color(hovered.stroke)
            })
            .group_active_named(GROUP, move |style: StyleRefinement| {
                style.bg(pressed.fill).border_color(pressed.stroke)
            });
    }
    layer
}

/// One arm of the check: the ink anchored at the arm's start grows it, and the
/// copy anchored at its end erases it from the start of the check.
fn bar(
    arm: Bar,
    ink: impl Fn(Pointer) -> AdaptiveColor + Copy + 'static,
    scale: AnimatedNode,
    anchored_at_start: bool,
) -> impl IntoElement {
    let ink = view()
        .w(px(arm.width))
        .h(px(arm.height))
        .rounded_full()
        .bg(move || ink(Pointer::Rest))
        .group_hover_named(GROUP, move |style: StyleRefinement| {
            style.bg(ink(Pointer::Hover))
        })
        .group_active_named(GROUP, move |style: StyleRefinement| {
            style.bg(ink(Pointer::Pressed))
        })
        .bind_transform(nsh_core::TransformKind::ScaleX, &scale);
    let ink = if anchored_at_start {
        ink.origin_top_left()
    } else {
        ink.origin_top_right()
    };
    view()
        .absolute()
        .left(px(arm.left))
        .top(px(arm.top))
        .w(px(arm.width))
        .h(px(arm.height))
        .rotate(nsh_core::geometry::deg(arm.rotation))
        .child(ink)
}

/// The mark's fill and stroke for one checked value and pointer state, as
/// `CheckBox_themeresources.xaml` composes its three brushes.
#[derive(Clone, Copy)]
struct Skin {
    fill: AdaptiveColor,
    stroke: AdaptiveColor,
}

fn skin(palette: Palette, state: CheckboxState, pointer: Pointer, disabled: bool) -> Skin {
    let marked = state != CheckboxState::Unchecked;
    let mixed = state == CheckboxState::Mixed;
    if disabled {
        // A disabled mark keeps its outline and loses the accent fill; the
        // empty box shows the page instead of a fill of its own. High contrast
        // swaps the accent fill for `GrayText`, the template's disabled fill.
        let fill = if marked {
            if palette.high_contrast {
                palette.disabled_text
            } else {
                palette.accent_fill_disabled
            }
        } else if palette.high_contrast {
            palette.surface
        } else {
            AdaptiveColor::TRANSPARENT
        };
        let stroke = if palette.high_contrast {
            palette.disabled_text
        } else {
            palette.control_strong_stroke_disabled
        };
        return Skin { fill, stroke };
    }
    if marked && !palette.high_contrast {
        // `AccentFillColorDefault` and its 90 % hover and 80 % pressed layers.
        let fill = match pointer {
            Pointer::Rest => palette.accent_fill,
            Pointer::Hover => palette.accent_fill_hover,
            Pointer::Pressed => palette.accent_fill_pressed,
        };
        return Skin { fill, stroke: fill };
    }
    if marked {
        // The high contrast dictionary inverts the accent fill.
        let fill = match (mixed, pointer) {
            (true, Pointer::Hover) => palette.action_text,
            (false, Pointer::Hover) => palette.control_strong_stroke,
            (false, Pointer::Pressed) => palette.control_alt_fill,
            _ => palette.action,
        };
        return Skin { fill, stroke: fill };
    }
    let fill = match pointer {
        Pointer::Rest => palette.control_alt_fill,
        Pointer::Hover => palette.control_alt_fill_hover,
        Pointer::Pressed => palette.control_alt_fill_pressed,
    };
    let stroke = if palette.high_contrast {
        match pointer {
            Pointer::Rest => palette.control_strong_stroke,
            Pointer::Hover | Pointer::Pressed => palette.action,
        }
    } else {
        match pointer {
            Pointer::Rest | Pointer::Hover => palette.control_strong_stroke,
            Pointer::Pressed => palette.control_strong_stroke_disabled,
        }
    };
    Skin { fill, stroke }
}

/// `TextOnAccentFillColorPrimary` and its pressed and disabled variants.
fn glyph_ink(
    palette: Palette,
    state: CheckboxState,
    pointer: Pointer,
    disabled: bool,
) -> AdaptiveColor {
    if disabled {
        if palette.high_contrast {
            palette.surface
        } else if state != CheckboxState::Unchecked {
            palette.on_accent_disabled
        } else {
            palette.surface
        }
    } else if !palette.high_contrast {
        match pointer {
            Pointer::Pressed => palette.on_accent_pressed,
            Pointer::Rest | Pointer::Hover => palette.on_accent,
        }
    } else if state == CheckboxState::Mixed {
        match pointer {
            Pointer::Hover => palette.action,
            Pointer::Rest | Pointer::Pressed => palette.action_text,
        }
    } else {
        match pointer {
            Pointer::Hover => palette.control_alt_fill,
            Pointer::Pressed => palette.control_strong_stroke,
            Pointer::Rest => palette.action_text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The composition stacks a 1.05 scale about the 48 unit box over a −24
    /// offset, then a 0.7 sprite at (24, 23); the mark is that box at 20 DIP and
    /// the template shifts the glyph down one DIP.
    fn mark_point((x, y): (f32, f32)) -> (f32, f32) {
        let sprite = (0.7 * x + 24.0, 0.7 * y + 23.0);
        let layer = (1.05 * sprite.0 - 1.2, 1.05 * sprite.1 - 1.2);
        let scale = MARK_SIZE / 48.0;
        (layer.0 * scale, layer.1 * scale + 1.0)
    }

    fn bar_between(a: (f32, f32), b: (f32, f32)) -> Bar {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let width = length + CHECK_STROKE;
        Bar {
            left: (a.0 + b.0) * 0.5 - width * 0.5,
            top: (a.1 + b.1) * 0.5 - CHECK_STROKE * 0.5,
            width,
            height: CHECK_STROKE,
            rotation: dy.atan2(dx).to_degrees(),
            start: 0.0,
            share: 0.0,
        }
    }

    fn assert_near(actual: f32, expected: f32, what: &str) {
        assert!(
            (actual - expected).abs() < 0.01,
            "{what}: {actual} is not {expected}"
        );
    }

    fn assert_bar(actual: Bar, expected: Bar) {
        assert_near(actual.left, expected.left, "left");
        assert_near(actual.top, expected.top, "top");
        assert_near(actual.width, expected.width, "width");
        assert_near(actual.height, expected.height, "height");
        assert_near(actual.rotation, expected.rotation, "rotation");
    }

    #[test]
    fn the_check_is_the_compositions_path_warped_into_the_mark() {
        // The marker's path: A(-15.172, 0.016), V(-5.0, 10.188), C(15.337, -10.337).
        let corner = mark_point((-15.172, 0.016));
        let vertex = mark_point((-5.0, 10.188));
        let tip = mark_point((15.337, -10.337));
        assert_bar(bar_between(corner, vertex), FIRST_ARM);
        assert_bar(bar_between(vertex, tip), SECOND_ARM);
        let first = (corner.0 - vertex.0).hypot(corner.1 - vertex.1);
        let second = (tip.0 - vertex.0).hypot(tip.1 - vertex.1);
        assert_near(FIRST_ARM.share, first / (first + second), "share");
    }

    #[test]
    fn the_indeterminate_line_is_the_compositions_dash() {
        // M(-11.75, -0.125) L(11.875, -0.125).
        let left = mark_point((-11.75, -0.125));
        let right = mark_point((11.875, -0.125));
        assert_bar(bar_between(left, right), INDETERMINATE);
        assert_near(FIRST_ARM.end(), SECOND_ARM.start, "contiguous arms");
        assert_near(SECOND_ARM.end(), 1.0, "the check ends at the path's end");
    }

    #[test]
    fn the_marker_frames_become_winui_milliseconds() {
        assert_near(DRAW_FRAMES * FRAME_MS, 316.666_7, "draw");
        assert_near(ERASE_FRAMES * FRAME_MS, 66.666_7, "erase");
    }

    #[test]
    fn a_segment_restarts_from_the_pose_the_composition_authored() {
        let draw = plan(Segment {
            from: CheckboxState::Unchecked,
            to: CheckboxState::Checked,
        });
        assert_eq!(draw.corner, (0.0, 1.0));
        assert_eq!(draw.tip, (0.0, 0.0));
        assert_near(draw.frames, DRAW_FRAMES, "draw frames");
        let erase = plan(Segment {
            from: CheckboxState::Checked,
            to: CheckboxState::Unchecked,
        });
        assert_eq!(erase.corner, (0.0, 0.0));
        assert_eq!(erase.tip, (1.0, 0.0));
        assert_near(erase.frames, ERASE_FRAMES, "erase frames");
        for (from, to) in [
            (CheckboxState::Checked, CheckboxState::Mixed),
            (CheckboxState::Unchecked, CheckboxState::Mixed),
            (CheckboxState::Mixed, CheckboxState::Unchecked),
        ] {
            assert_near(plan(Segment { from, to }).frames, 0.0, "instant swap");
        }
        assert_eq!(ink_at_rest(CheckboxState::Mixed), (0.0, 0.0));
        // The checked pose holds both trims complete: the corner trim's end and
        // the tip trim's start, which is how the composition authors it.
        assert_eq!(ink_at_rest(CheckboxState::Checked), (1.0, 1.0));
    }

    #[test]
    fn the_queue_finishes_the_active_segment_before_the_next() {
        let mut transitions = Transitions::default();
        assert!(transitions.push(CheckboxState::Checked).is_some());
        transitions.running = true;
        assert_eq!(transitions.push(CheckboxState::Unchecked), None);
        assert_eq!(transitions.push(CheckboxState::Checked), None);
        assert_eq!(transitions.push(CheckboxState::Unchecked), None);
        assert_eq!(transitions.push(CheckboxState::Checked), None);
        // Four segments wait; the fifth starts the oldest without waiting.
        assert!(transitions.push(CheckboxState::Unchecked).is_some());
        assert_eq!(transitions.pending.len(), QUEUE_LENGTH);
    }
}
