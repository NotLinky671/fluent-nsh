//! Controlled three-state CheckBox and its animated WinUI mark.

use std::collections::VecDeque;

use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use super::interaction::focus;
use crate::theme::{FluentTheme, Palette, edge, shade, veil};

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

/// A three-state checkbox. The callback proposes a value; the caller owns it.
pub fn fluent_checkbox(
    label: &'static str,
    state: impl Into<Prop<CheckboxState>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(CheckboxState) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let palette = theme.palette;
    let state = state.into();
    let disabled = disabled.into();
    let motion = CheckboxMotion::new(theme, state);
    nsh_base::checkbox()
        .accessibility_label(label)
        .checked(move || state.get() == CheckboxState::Checked)
        .indeterminate(move || state.get() == CheckboxState::Mixed)
        .disabled(disabled)
        .on_change(move |checked: &bool| {
            change(if *checked {
                CheckboxState::Checked
            } else {
                CheckboxState::Unchecked
            })
        })
        // `CheckBoxHeight`, `CheckBoxMinWidth` and `CheckBoxPadding`: the mark
        // sits at the control's left edge and the label starts at 28 DIP with
        // its first line 5 DIP down.
        .min_h(px(32.0))
        .min_w(px(120.0))
        .max_w(relative(1.0))
        .self_start()
        .flex_row()
        .items_start()
        .gap_2()
        .px(px(0.0))
        .bg(if palette.high_contrast {
            palette.surface
        } else {
            AdaptiveColor::TRANSPARENT
        })
        .rounded(px(4.0))
        .group_named(GROUP)
        .focus_visible(move |s| focus(s, palette))
        .indicator_style(|s| {
            s.size(px(MARK_SIZE))
                .flex_shrink_0()
                .relative()
                .self_center()
        })
        .indicator(indicator(palette, motion, state, disabled))
        .child(
            view().pt(px(5.0)).min_w(px(0.0)).flex_shrink(1.0).child(
                text(label)
                    .text_size(px(14.0))
                    .text_color(move || label_ink(palette, state.get(), disabled.get()))
                    .accessibility_elements_hidden(true),
            ),
        )
}

/// `CheckBoxSize`: the mark's box, and the space the check's ink is measured in.
const MARK_SIZE: f32 = 20.0;
/// The state group the mark's box listens to for hover and press.
const GROUP: &str = "fluent-checkbox";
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
    top: 9.349_2,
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
    /// The last state asked for, which can be ahead of the drawing.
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
        // Mixed has no transition marker: its static glyph must replace the
        // check now, not share the mark while an older segment plays.
        if from == CheckboxState::Mixed || to == CheckboxState::Mixed {
            self.pending.clear();
            return Some(Segment { from, to });
        }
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
struct CheckboxMotion {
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
        // Both tracks cover the same path. Paint just one at rest so translucent
        // ink does not get blended twice on initially checked or disabled rows.
        CheckboxState::Checked => (1.0, 0.0),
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
    fn new(theme: FluentTheme, state: Prop<CheckboxState>) -> Self {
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
fn indicator(
    palette: Palette,
    motion: CheckboxMotion,
    state: Prop<CheckboxState>,
    disabled: Prop<bool>,
) -> impl IntoElement {
    let ink = move |style| glyph_style(style, palette, state.get(), disabled.get());
    let corner_arms = motion.corner_arms;
    let tip_arms = motion.tip_arms;
    view()
        .size(px(MARK_SIZE))
        .relative()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(
            view()
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .size(px(MARK_SIZE))
                .rounded(px(MARK_RADIUS))
                .border_1()
                .style_with(move |style| {
                    let (state, disabled) = (state.get(), disabled.get());
                    pointer_styles(style, disabled, |style, pointer| {
                        let skin = skin(palette, state, pointer, disabled);
                        style.bg(skin.fill).border_color(skin.stroke)
                    })
                }),
        )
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
                .style_with(ink)
                .opacity(move || {
                    if state.get() == CheckboxState::Mixed {
                        1.0_f32
                    } else {
                        0.0_f32
                    }
                }),
        )
}

/// Rebuild the complete style, including group variants, when the app's
/// value or disabled flag changes. Static group closures would freeze them
/// at mount; a disabled mark must not take the group's hover or press style.
fn pointer_styles(
    style: StyleRefinement,
    disabled: bool,
    paint: impl Fn(StyleRefinement, Pointer) -> StyleRefinement,
) -> StyleRefinement {
    let style = paint(style, Pointer::Rest);
    if disabled {
        style
    } else {
        style
            .group_hover_named(GROUP, |s| paint(s, Pointer::Hover))
            .group_active_named(GROUP, |s| paint(s, Pointer::Pressed))
    }
}

fn glyph_style(
    style: StyleRefinement,
    palette: Palette,
    state: CheckboxState,
    disabled: bool,
) -> StyleRefinement {
    pointer_styles(style, disabled, |style, pointer| {
        style.bg(glyph_ink(palette, state, pointer, disabled))
    })
}

fn label_ink(palette: Palette, state: CheckboxState, disabled: bool) -> AdaptiveColor {
    match (palette.high_contrast, disabled, state) {
        (true, true, _) => palette.disabled_text,
        (true, false, CheckboxState::Unchecked | CheckboxState::Checked) => {
            palette.accent_fill_hover
        }
        (false, true, _) => edge(shade(92.0 / 255.0), veil(93.0 / 255.0)),
        _ => palette.ink,
    }
}

/// One arm of the check: the ink anchored at the arm's start grows it, and the
/// copy anchored at its end erases it from the start of the check.
fn bar(
    arm: Bar,
    ink: impl Fn(StyleRefinement) -> StyleRefinement + 'static,
    scale: AnimatedNode,
    anchored_at_start: bool,
) -> impl IntoElement {
    let ink = view()
        .w(px(arm.width))
        .h(px(arm.height))
        .rounded_full()
        .style_with(ink)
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
    use CheckboxState::{Checked, Mixed, Unchecked};
    use Pointer::{Hover, Pressed, Rest};

    let (fill, stroke) = if palette.high_contrast {
        // These shared contrast tokens resolve to the system brushes.
        let (face, text) = (palette.control_fill, palette.accent_fill_hover);
        let (highlight, highlight_text) = (palette.action, palette.action_text);
        let gray = palette.disabled_text;
        match (state, pointer, disabled) {
            (Unchecked, _, true) => (palette.surface, gray),
            (_, _, true) => (gray, gray),
            (Unchecked, Rest, false) => (face, text),
            (Unchecked | Mixed, Hover, false) => (highlight_text, highlight),
            (Checked, Hover, false) => (text, text),
            (Checked, Pressed, false) => (face, face),
            _ => (highlight, highlight),
        }
    } else {
        let strong = edge(shade(114.0 / 255.0), veil(139.0 / 255.0));
        let strong_disabled = edge(shade(55.0 / 255.0), veil(40.0 / 255.0));
        match (state, pointer, disabled) {
            (Unchecked, _, true) => (AdaptiveColor::TRANSPARENT, strong_disabled),
            (_, _, true) => (palette.accent_fill_disabled, strong_disabled),
            // ControlAltFillColorSecondary is black in both themes. Only the
            // Tertiary and Quarternary dark fills use a white overlay.
            (Unchecked, Rest, false) => (edge(shade(6.0 / 255.0), shade(25.0 / 255.0)), strong),
            (Unchecked, Hover, false) => (edge(shade(15.0 / 255.0), veil(11.0 / 255.0)), strong),
            (Unchecked, Pressed, false) => (
                edge(shade(24.0 / 255.0), veil(18.0 / 255.0)),
                strong_disabled,
            ),
            (_, pointer, false) => {
                let fill = match pointer {
                    Rest => palette.accent_fill,
                    Hover => palette.accent_fill_hover,
                    Pressed => palette.accent_fill_pressed,
                };
                (fill, fill)
            }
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
    use CheckboxState::{Checked, Mixed, Unchecked};
    use Pointer::{Hover, Pressed, Rest};

    if palette.high_contrast {
        match (state, pointer, disabled) {
            (Unchecked, _, true) => palette.disabled_text,
            (_, _, true) => palette.surface,
            (Unchecked, Rest, false) | (Checked, Hover, false) => palette.control_fill,
            (Unchecked | Mixed, Hover, false) => palette.action,
            (Checked, Pressed, false) => palette.accent_fill_hover,
            _ => palette.action_text,
        }
    } else if disabled {
        palette.on_accent_disabled
    } else if pointer == Pressed && state != Unchecked {
        palette.on_accent_pressed
    } else {
        palette.on_accent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The composition stacks a 1.05 scale about the 48 unit box over a −24
    /// offset, then a 0.7 sprite at (24, 23); the mark is that box at 20 DIP and
    /// the template shifts the glyph down one DIP.
    fn mark_point((x, y): (f32, f32), sprite_y: f32, template_y: f32) -> (f32, f32) {
        let sprite = (0.7 * x + 24.0, 0.7 * y + sprite_y);
        let layer = (1.05 * sprite.0 - 1.2, 1.05 * sprite.1 - 1.2);
        let scale = MARK_SIZE / 48.0;
        (layer.0 * scale, layer.1 * scale + template_y)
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
        let corner = mark_point((-15.172, 0.016), 23.0, 1.0);
        let vertex = mark_point((-5.0, 10.188), 23.0, 1.0);
        let tip = mark_point((15.337, -10.337), 23.0, 1.0);
        assert_bar(bar_between(corner, vertex), FIRST_ARM);
        assert_bar(bar_between(vertex, tip), SECOND_ARM);
        let first = (corner.0 - vertex.0).hypot(corner.1 - vertex.1);
        let second = (tip.0 - vertex.0).hypot(tip.1 - vertex.1);
        assert_near(FIRST_ARM.share, first / (first + second), "share");
    }

    #[test]
    fn the_indeterminate_line_is_the_compositions_dash() {
        // M(-11.75, -0.125) L(11.875, -0.125).
        // The dash sprite is offset by (24, 24), with zero template margin.
        let left = mark_point((-11.75, -0.125), 24.0, 0.0);
        let right = mark_point((11.875, -0.125), 24.0, 0.0);
        assert_bar(bar_between(left, right), INDETERMINATE);
        assert_near(FIRST_ARM.end(), SECOND_ARM.start, "contiguous arms");
        assert_near(SECOND_ARM.end(), 1.0, "the check ends at the path's end");
    }

    #[test]
    fn dark_unchecked_resolves_the_authored_black_overlay() {
        let skin = skin(
            Palette::STANDARD,
            CheckboxState::Unchecked,
            Pointer::Rest,
            false,
        );
        assert_eq!(skin.fill.dark, shade(25.0 / 255.0));
    }

    #[test]
    fn contrast_mixed_hover_uses_separate_fill_and_stroke() {
        let palette = FluentTheme::system().with_high_contrast_preview().palette();
        let skin = skin(palette, CheckboxState::Mixed, Pointer::Hover, false);
        assert_eq!(skin.fill, palette.action_text);
        assert_eq!(skin.stroke, palette.action);
        assert_eq!(
            glyph_ink(palette, CheckboxState::Mixed, Pointer::Hover, false),
            palette.action
        );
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
            (CheckboxState::Mixed, CheckboxState::Checked),
        ] {
            assert_near(plan(Segment { from, to }).frames, 0.0, "instant swap");
        }
        assert_eq!(ink_at_rest(CheckboxState::Mixed), (0.0, 0.0));
        assert_eq!(ink_at_rest(CheckboxState::Checked), (1.0, 0.0));
    }

    #[test]
    fn mixed_interrupts_the_draw_and_discards_older_requests() {
        use CheckboxState::{Checked, Mixed, Unchecked};
        let mut transitions = Transitions {
            requested: Some(Unchecked),
            ..Transitions::default()
        };
        assert!(transitions.push(Checked).is_some());
        transitions.running = true;
        assert!(transitions.push(Unchecked).is_none());
        let mixed = transitions.push(Mixed).expect("mixed must not wait");
        assert_eq!(plan(mixed).corner, (0.0, 0.0));
        assert_eq!(plan(mixed).tip, (0.0, 0.0));
        assert!(transitions.pending.is_empty());
        let checked = transitions
            .push(Checked)
            .expect("leaving mixed must not wait");
        assert_eq!(plan(checked).corner, (1.0, 1.0));
        assert_eq!(plan(checked).tip, (0.0, 0.0));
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
