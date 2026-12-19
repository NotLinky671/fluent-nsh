//! WinUI's `ToggleSwitch`: the 40 by 20 track, its 20 by 20 knob with a 12 DIP
//! dot, the header and the On/Off content, drawn from
//! `ToggleSwitch_themeresources.xaml`. NSH owns the checked value and
//! activation; this module draws the control and keeps the two-state look.

use std::rc::Rc;

use nsh_core::element::{ClaimRequest, ResponderEvent, StyleRefinement, TouchClaim};
use nsh_core::keymap::Key;
use nsh_core::prelude::*;
use nsh_core::{ClipInset, PanActivation};

use super::interaction::focus;
use super::toggle_input::toggle_keyboard;
use crate::theme::{FluentTheme, Palette, edge, shade, veil};

/// `ToggleSwitchThemeMinWidth`.
const MIN_WIDTH: f32 = 154.0;
/// The track's 40 by 20 DIP bounds (`OuterBorder`).
const TRACK_WIDTH: f32 = 40.0;
const TRACK_HEIGHT: f32 = 20.0;
/// `RadiusX="10"`: half the track's height.
const TRACK_RADIUS: f32 = 10.0;
/// `SwitchKnob`: the 20 by 20 container the dot sits in.
const KNOB_SIZE: f32 = 20.0;
/// `RepositionThemeAnimation`'s FromHorizontalOffset: the knob's travel, which
/// puts a checked knob flush with the track's right edge.
const KNOB_TRAVEL: f32 = TRACK_WIDTH - KNOB_SIZE;
/// Favor the short horizontal drag without blocking a vertical scroll at
/// pointer-down. The native gesture gate picks the first axis to cross.
const DRAG_GESTURE: PanActivation = PanActivation::horizontal(px(1.0), px(2.0));
/// `SwitchKnobOff`/`SwitchKnobOn`: the resting dot's diameter.
const DOT_SIZE: f32 = 12.0;
const DOT_INSET: f32 = (KNOB_SIZE - DOT_SIZE) / 2.0;
/// The 12 DIP column between the track and the On/Off content.
const COLUMN_GAP: f32 = 12.0;
/// `ToggleSwitchTopHeaderMargin`'s bottom edge (0,0,0,4).
const HEADER_GAP: f32 = 4.0;
/// `ToggleSwitchPreContentMargin` plus the track plus
/// `ToggleSwitchPostContentMargin`: the switch row's height.
const ROW_HEIGHT: f32 = 40.0;
/// `ControlFasterAnimationDuration`: the track's cross-fade and the knob's
/// growth. `ControlFastAnimationDuration` is the knob's travel, an
/// approximation of the template's preconfigured `RepositionThemeAnimation`.
const FADE_MS: f32 = 83.0;
const SLIDE_MS: f32 = 167.0;
/// PointerOver grows the 12 DIP dot to 14.
const DOT_HOVER_SIZE: f32 = 14.0;
const DOT_HOVER_INSET: f32 = (KNOB_SIZE - DOT_HOVER_SIZE) / 2.0;
/// Pressed grows it to a 17 by 14 capsule: the template gives the knob's
/// content width 17 and height 14 while keeping `CornerRadius=7`, so the ends
/// stay round instead of stretching into an ellipse.
const DOT_PRESSED_WIDTH: f32 = 17.0;
const DOT_PRESSED_HEIGHT: f32 = 14.0;
/// The template's pressed shapes keep a 3 DIP margin on the track's outer
/// side and grow flush against the knob's inner edge.
const DOT_PRESSED_MARGIN: f32 = 3.0;
const DOT_PRESSED_TOP: f32 = (KNOB_SIZE - DOT_PRESSED_HEIGHT) / 2.0;
/// The initial press repositions the still-round dot toward the track centre.
const DOT_PRESS_NUDGE: f32 = DOT_INSET - DOT_HOVER_INSET;
/// `CornerRadius=7` on both knob shapes: a circle at 12 DIP, the capsule's
/// half-height at 14 DIP.
const DOT_RADIUS: f32 = 7.0;
/// The state group the track and dot listen to for hover and press.
pub(super) const GROUP: &str = "fluent-toggle-switch";

/// The pointer's place in WinUI's `CommonStates`, modulo the checked value.
#[derive(Clone, Copy)]
enum Pointer {
    Rest,
    Hover,
    Pressed,
}

fn knob_endpoint(checked: bool) -> f32 {
    if checked { KNOB_TRAVEL } else { 0.0 }
}

/// WinUI accumulates pointer travel even after the knob hits an end. Keep
/// that logical travel separate from paint so overshoot must be retraced.
#[derive(Clone, Copy)]
struct KnobDrag {
    checked_on_press: bool,
    delta: f32,
    moved: bool,
}

impl KnobDrag {
    fn new(checked_on_press: bool) -> Self {
        Self {
            checked_on_press,
            delta: 0.0,
            moved: false,
        }
    }

    fn update(&mut self, delta: f32) {
        self.delta = delta;
        self.moved |= delta != 0.0;
    }

    fn position(self) -> f32 {
        knob_endpoint(self.checked_on_press) + self.delta
    }

    fn preview(self) -> f32 {
        self.position().clamp(0.0, KNOB_TRAVEL)
    }

    fn painted_translation(self) -> f32 {
        // Move the full capsule between the inset edges, regardless of which
        // side's dot is visible. Keep the raw 20 DIP gesture for release.
        let capsule_travel = TRACK_WIDTH - 2.0 * DOT_PRESSED_MARGIN - DOT_PRESSED_WIDTH;
        let origin = if self.checked_on_press {
            KNOB_TRAVEL - capsule_travel
        } else {
            0.0
        };
        origin + self.preview() * (capsule_travel / KNOB_TRAVEL)
    }

    fn proposal(self) -> Option<bool> {
        let half = KNOB_TRAVEL / 2.0;
        let crossed = if self.checked_on_press {
            self.position() <= half
        } else {
            self.position() >= half
        };
        (self.moved && crossed).then_some(!self.checked_on_press)
    }
}

#[derive(Clone, Copy)]
struct TrackSkin {
    fill: AdaptiveColor,
    stroke: AdaptiveColor,
}

/// The track's fill and stroke for one checked value and pointer state, as
/// `ToggleSwitch_themeresources.xaml` composes its brushes. The checked track
/// only has a stroke in high contrast.
fn track_skin(palette: Palette, checked: bool, pointer: Pointer, disabled: bool) -> TrackSkin {
    use Pointer::{Hover, Pressed, Rest};

    if palette.high_contrast {
        // These shared contrast tokens resolve to the system brushes.
        let (fill, stroke) = match (checked, disabled) {
            (true, true) => (palette.surface, palette.disabled_text),
            (false, true) => (AdaptiveColor::TRANSPARENT, palette.disabled_text),
            (true, false) => (palette.action, palette.action),
            (false, false) => (AdaptiveColor::TRANSPARENT, palette.ink),
        };
        let _ = pointer;
        return TrackSkin { fill, stroke };
    }

    let strong = edge(shade(114.0 / 255.0), veil(139.0 / 255.0));
    let strong_disabled = edge(shade(55.0 / 255.0), veil(40.0 / 255.0));
    if disabled {
        return if checked {
            TrackSkin {
                fill: palette.accent_fill_disabled,
                stroke: palette.accent_fill_disabled,
            }
        } else {
            TrackSkin {
                fill: AdaptiveColor::TRANSPARENT,
                stroke: strong_disabled,
            }
        };
    }
    let (fill, stroke) = match (checked, pointer) {
        (false, Rest) => (edge(shade(6.0 / 255.0), shade(25.0 / 255.0)), strong),
        (false, Hover) => (edge(shade(15.0 / 255.0), veil(11.0 / 255.0)), strong),
        (false, Pressed) => (
            edge(shade(24.0 / 255.0), veil(18.0 / 255.0)),
            strong_disabled,
        ),
        (true, Rest) => (palette.accent_fill, palette.accent_fill),
        (true, Hover) => (palette.accent_fill_hover, palette.accent_fill_hover),
        (true, Pressed) => (palette.accent_fill_pressed, palette.accent_fill_pressed),
    };
    TrackSkin { fill, stroke }
}

/// Only the rounded clip interpolates. The layout offset changes immediately
/// on press, so the first pose is still round, just repositioned. Subtract
/// that offset in clip space to land at the template's 3 DIP outer margin.
fn dot_clip(pointer: Pointer, outer_right: bool) -> ClipInset {
    let (outer, inner, vertical) = match pointer {
        Pointer::Rest => (DOT_INSET, DOT_INSET, DOT_INSET),
        Pointer::Hover => (DOT_HOVER_INSET, DOT_HOVER_INSET, DOT_HOVER_INSET),
        Pointer::Pressed => {
            let outer = DOT_PRESSED_MARGIN - DOT_PRESS_NUDGE;
            (
                outer,
                KNOB_SIZE - DOT_PRESSED_WIDTH - outer,
                DOT_PRESSED_TOP,
            )
        }
    };
    let (left, right) = if outer_right {
        (inner, outer)
    } else {
        (outer, inner)
    };
    ClipInset::new()
        .left(px(left))
        .right(px(right))
        .top(px(vertical))
        .bottom(px(vertical))
        .rounded(px(DOT_RADIUS))
}

fn dot_offset(pointer: Pointer, outer_right: bool) -> f32 {
    match (pointer, outer_right) {
        (Pointer::Pressed, true) => -DOT_PRESS_NUDGE,
        (Pointer::Pressed, false) => DOT_PRESS_NUDGE,
        _ => 0.0,
    }
}

/// One of the template's two knob dots, painted through an animatable clip.
/// Its width changes without scaling the rounded ends or relaying out the row.
fn knob_dot(
    theme: FluentTheme,
    outer_right: bool,
    checked: Prop<bool>,
    disabled: Prop<bool>,
    held: Signal<bool>,
) -> View {
    let palette = theme.palette;
    view()
        .absolute()
        .top(px(0.0))
        .size(px(KNOB_SIZE))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(move || dot_color(palette, outer_right, disabled.get()))
        .opacity(move || {
            if checked.get() == outer_right {
                1.0_f32
            } else {
                0.0
            }
        })
        .style_with(move |style| {
            pointer_styles(style, disabled.get(), held.get(), |style, pointer| {
                style
                    .left(px(dot_offset(pointer, outer_right)))
                    .clip_path(dot_clip(pointer, outer_right))
            })
        })
        .transition_clip_path()
        .duration(move || {
            if theme.reduced_motion() || disabled.get() {
                0.0
            } else {
                FADE_MS
            }
        })
        .ease_bezier(0.0, 0.0, 0.0, 1.0)
}

/// The dot's fill changes instantly, following WinUI's On/Off and disabled brushes.
fn dot_color(palette: Palette, checked: bool, disabled: bool) -> AdaptiveColor {
    match (checked, disabled) {
        (true, true) => palette.on_accent_disabled,
        (false, true) => palette.disabled_text,
        (true, false) => palette.on_accent,
        (false, false) => {
            if palette.high_contrast {
                palette.ink
            } else {
                palette.muted
            }
        }
    }
}

fn ink(palette: Palette, disabled: bool) -> AdaptiveColor {
    if disabled {
        palette.disabled_text
    } else {
        palette.ink
    }
}

/// A captured press stays visually pressed outside the hit target, even
/// after the platform cancels its ordinary click. Disabled always wins.
fn pointer_styles(
    style: StyleRefinement,
    disabled: bool,
    held: bool,
    paint: impl Fn(StyleRefinement, Pointer) -> StyleRefinement,
) -> StyleRefinement {
    if held && !disabled {
        return paint(style, Pointer::Pressed);
    }
    let style = paint(style, Pointer::Rest);
    if disabled {
        style
    } else {
        style
            .group_hover_named(GROUP, |s| paint(s, Pointer::Hover))
            .group_active_named(GROUP, |s| paint(s, Pointer::Pressed))
    }
}

/// One On/Off content presenter: both sit in the template's third column and
/// only the matching one is opaque. They stay in the grid so the row keeps the
/// wider label's width.
fn content_text(
    content: Prop<Option<SharedString>>,
    palette: Palette,
    checked: Prop<bool>,
    disabled: Prop<bool>,
    on: bool,
) -> nsh_core::element::Text {
    text(move || content.get().unwrap_or_default())
        .row_start(1)
        .col_start(1)
        .text_size(px(14.0))
        .text_color(move || ink(palette, disabled.get()))
        .opacity(move || if checked.get() == on { 1.0_f32 } else { 0.0 })
        .accessibility_elements_hidden(true)
}

fn shell(
    theme: FluentTheme,
    header: Prop<Option<SharedString>>,
    on_content: Prop<Option<SharedString>>,
    off_content: Prop<Option<SharedString>>,
    checked: Prop<bool>,
    disabled: Prop<bool>,
    change: impl Fn(bool) + 'static,
) -> nsh_base::ToggleElement {
    let palette = theme.palette;
    let drag = stored(None::<KnobDrag>);
    let activation_delta = stored(0.0_f32);
    let held = signal(false);
    let preview = signal(None::<f32>);
    let hit_target = element_ref();
    let change: Rc<dyn Fn(bool)> = Rc::new(change);
    let fade_ms = move || if theme.reduced_motion() { 0.0 } else { FADE_MS };
    let slide_ms = move || {
        if theme.reduced_motion() || preview.get().is_some() {
            0.0
        } else {
            SLIDE_MS
        }
    };

    // `OuterBorder`: the off fill and stroke. It fades out as the checked fill
    // fades in, exactly as `ToggleStates` fades the two rectangles.
    let off = view()
        .absolute()
        .inset(px(0.0))
        .rounded(px(TRACK_RADIUS))
        .border_1()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .style_with(move |style| {
            let disabled_now = disabled.get();
            pointer_styles(style, disabled_now, held.get(), move |style, pointer| {
                let skin = track_skin(palette, false, pointer, disabled_now);
                style.bg(skin.fill).border_color(skin.stroke)
            })
        })
        .opacity(move || if checked.get() { 0.0_f32 } else { 1.0 })
        .transition_opacity()
        .duration(fade_ms)
        .ease_linear();
    // `SwitchKnobBounds`: the checked fill. High contrast uses a 1 DIP
    // outline, including GrayText around a Window-colored disabled track.
    let on = view()
        .absolute()
        .inset(px(0.0))
        .rounded(px(TRACK_RADIUS))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .style_with(move |style| {
            let disabled_now = disabled.get();
            pointer_styles(style, disabled_now, held.get(), move |style, pointer| {
                let skin = track_skin(palette, true, pointer, disabled_now);
                let style = style.bg(skin.fill);
                if palette.high_contrast {
                    style.border_1().border_color(skin.stroke)
                } else {
                    style
                }
            })
        })
        .opacity(move || if checked.get() { 1.0_f32 } else { 0.0 })
        .transition_opacity()
        .duration(fade_ms)
        .ease_linear();
    // `SwitchKnobOn`/`SwitchKnobOff` are two shapes in the template, swapped
    // instantly: one hugs the track's left edge, the other its right edge.
    let dot_off = knob_dot(theme, false, checked, disabled, held);
    let dot_on = knob_dot(theme, true, checked, disabled, held);
    // Follow the pointer without lag, then use the same slide transition to
    // settle at the endpoint the caller actually accepted.
    let knob = view()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .w(px(KNOB_SIZE))
        .h(px(KNOB_SIZE))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .translate_x(move || {
            px(preview
                .get()
                .unwrap_or_else(|| knob_endpoint(checked.get())))
        })
        .transition_transform()
        .duration(slide_ms)
        .ease_bezier(0.0, 0.0, 0.0, 1.0)
        .child(dot_off)
        .child(dot_on);
    let track = view()
        .relative()
        .w(px(TRACK_WIDTH))
        .h(px(TRACK_HEIGHT))
        .flex_shrink_0()
        .child(off)
        .child(on)
        .child(knob);

    let content = view()
        .grid()
        .items_center()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(content_text(on_content, palette, checked, disabled, true))
        .child(content_text(off_content, palette, checked, disabled, false));

    let cancel_drag = move || {
        if drag.replace(None).is_some() {
            hit_target.cancel_press();
            preview.set(None);
            held.set(false);
        }
    };
    effect(move || {
        let checked_now = checked.get();
        if disabled.get()
            || drag
                .get()
                .is_some_and(|d| d.checked_on_press != checked_now)
        {
            cancel_drag();
        }
    });
    let drag_change = Rc::clone(&change);
    let tap_change = Rc::clone(&change);
    // WinUI's transparent Thumb spans the track and state label, not the
    // header. Target native taps here too, so cancelling a tap cannot suppress
    // UI Automation activation on the outer toggle.
    let row = view()
        .element_ref(&hit_target)
        .disabled(disabled)
        .accessibility_elements_hidden(true)
        .on_press(move |_: &()| {
            if !disabled.get_untracked() {
                tap_change(!checked.get_untracked());
            }
        })
        .flex_row()
        .items_center()
        .gap(px(COLUMN_GAP))
        .h(px(ROW_HEIGHT))
        .pan_enabled(move || !disabled.get())
        .claim_touches(
            TouchClaim::on_pan(DRAG_GESTURE).ask(move |request: &ClaimRequest| {
                if !disabled.get_untracked() {
                    // The responder resets its gesture origin on grant. Keep the
                    // travel already measured by the native gesture gate.
                    activation_delta.replace(request.event.gesture.delta.x.0);
                    request.claim();
                }
            }),
        )
        .keep_touches(true)
        .on_responder_grant(move |_: &ResponderEvent| {
            let mut state = KnobDrag::new(checked.get_untracked());
            state.update(activation_delta.get());
            hit_target.cancel_press();
            drag.replace(Some(state));
            preview.set(Some(state.painted_translation()));
            held.set(true);
        })
        .on_responder_move(move |event: &ResponderEvent| {
            let Some(mut state) = drag.get() else { return };
            state.update(activation_delta.get() + event.gesture.delta.x.0);
            drag.replace(Some(state));
            preview.set(Some(state.painted_translation()));
        })
        .on_responder_release(move |_: &ResponderEvent| {
            let state = drag.replace(None);
            preview.set(None);
            held.set(false);
            if let Some(state) = state
                && !disabled.get_untracked()
                && checked.get_untracked() == state.checked_on_press
                && let Some(next) = state.proposal()
            {
                drag_change(next);
            }
        })
        .on_responder_terminate(move |_: &ResponderEvent| cancel_drag())
        .child(track)
        .child(content);

    let header_row = view()
        .pb(px(HEADER_GAP))
        .style_when(move || header.get().is_none(), |style| style.hidden())
        .pointer_events(PointerEvents::None)
        .child(
            text(move || header.get().unwrap_or_default())
                .text_size(px(14.0))
                .text_color(move || ink(palette, disabled.get()))
                .accessibility_elements_hidden(true),
        );

    let pending = signal(None::<Key>);
    let key_change = Rc::clone(&change);
    let root = nsh_base::toggle()
        .pressed(checked)
        .disabled(disabled)
        .accessibility_label(header)
        .flex_col()
        .self_start()
        .min_w(px(MIN_WIDTH))
        .rounded(px(4.0))
        .group_named(GROUP)
        .focus_visible(move |style| focus(style, palette))
        .child(header_row)
        .child(row)
        .on_change(move |checked: &bool| change(*checked));
    toggle_keyboard(root, pending, disabled, move || {
        key_change(!checked.get_untracked())
    })
}

/// WinUI's `ToggleSwitch`: a 40 by 20 track whose 12 DIP dot slides to the
/// accent side when `checked`, with the default `On` and `Off` content.
///
/// `header` is the label above the track and the control's accessible name,
/// like `ToggleSwitch.Header`; it is hidden when `None`. `change` proposes a
/// value and the caller owns `checked`, so one signal can drive the switch and
/// whatever it turns on.
///
/// Space and Enter activate once on release. Windows exposes the control's
/// Toggle pattern (`IToggleProvider`); NSH's toggle supplies it.
///
/// The example WinUI Gallery shows for this control pairs the custom-content
/// switch with a `ProgressRing` driven by `IsOn`; see
/// `docs/controls/toggle-switch.md`.
pub fn fluent_toggle_switch(
    header: impl Into<Prop<Option<SharedString>>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
) -> nsh_base::ToggleElement {
    fluent_toggle_switch_with_content(
        header,
        Some(SharedString::from("On")),
        Some(SharedString::from("Off")),
        checked,
        disabled,
        change,
    )
}

/// [`fluent_toggle_switch`] with WinUI's `OnContent` and `OffContent`: the
/// text after the track, swapped when the value changes. Pass `None` to leave
/// one side blank.
pub fn fluent_toggle_switch_with_content(
    header: impl Into<Prop<Option<SharedString>>>,
    on_content: impl Into<Prop<Option<SharedString>>>,
    off_content: impl Into<Prop<Option<SharedString>>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
) -> nsh_base::ToggleElement {
    shell(
        FluentTheme::current(),
        header.into(),
        on_content.into(),
        off_content.into(),
        checked.into(),
        disabled.into(),
        change,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_near(actual: f32, expected: f32, what: &str) {
        assert!(
            (actual - expected).abs() < 0.01,
            "{what}: {actual} is not {expected}"
        );
    }

    #[test]
    fn the_off_track_is_control_alt_fill_secondary_over_a_strong_stroke() {
        let palette = Palette::STANDARD;
        let rest = track_skin(palette, false, Pointer::Rest, false);
        assert_eq!(rest.fill, edge(shade(6.0 / 255.0), shade(25.0 / 255.0)));
        assert_eq!(rest.stroke, edge(shade(114.0 / 255.0), veil(139.0 / 255.0)));
        let pressed = track_skin(palette, false, Pointer::Pressed, false);
        assert_eq!(pressed.fill, edge(shade(24.0 / 255.0), veil(18.0 / 255.0)));
    }

    #[test]
    fn the_checked_track_is_accent_with_no_stroke() {
        let palette = Palette::STANDARD;
        let on = track_skin(palette, true, Pointer::Rest, false);
        assert_eq!(on.fill, palette.accent_fill);
        assert_eq!(on.stroke, palette.accent_fill, "OnStrokeThickness is 0");
    }

    #[test]
    fn disabled_keeps_the_checked_fill_or_the_unchecked_stroke() {
        let palette = Palette::STANDARD;
        let off = track_skin(palette, false, Pointer::Hover, true);
        assert_eq!(off.fill, AdaptiveColor::TRANSPARENT);
        assert_eq!(off.stroke, edge(shade(55.0 / 255.0), veil(40.0 / 255.0)));
        let on = track_skin(palette, true, Pointer::Hover, true);
        assert_eq!(on.fill, palette.accent_fill_disabled);
    }

    #[test]
    fn drag_gesture_yields_to_vertical_scrolling() {
        let point = |x, y| Point { x: px(x), y: px(y) };
        let origin = point(0.0, 0.0);
        for direction in [1.0, -1.0] {
            assert_eq!(
                DRAG_GESTURE.decide_move(origin, point(direction * 2.0, 0.0)),
                Some(true),
            );
            assert_eq!(
                DRAG_GESTURE.decide_move(origin, point(direction * 2.0, 14.0)),
                Some(false),
            );
        }
        assert_eq!(DRAG_GESTURE.decide(px(0.0), px(0.0)), None);
    }

    #[test]
    fn the_knob_dot_reports_secondary_off_and_on_accent_on() {
        let palette = Palette::STANDARD;
        assert_eq!(dot_color(palette, false, false), palette.muted);
        assert_eq!(dot_color(palette, true, false), palette.on_accent);
        assert_eq!(dot_color(palette, false, true), palette.disabled_text);
        assert_eq!(dot_color(palette, true, true), palette.on_accent_disabled);
    }

    #[test]
    fn pointer_sizes_match_the_template() {
        assert_near(DOT_HOVER_SIZE, 14.0, "hover dot");
        assert_near(DOT_PRESSED_WIDTH, 17.0, "pressed dot width");
        assert_near(DOT_PRESSED_HEIGHT, 14.0, "pressed dot height");
        assert_near(DOT_PRESSED_HEIGHT / 2.0, DOT_RADIUS, "capsule radius");
        assert_near(DOT_PRESSED_MARGIN, 3.0, "pressed outer margin");
        assert_near(
            KNOB_SIZE - DOT_PRESSED_WIDTH,
            DOT_PRESSED_MARGIN,
            "pressed capsule grows flush to the knob's inner edge",
        );
        assert_near(KNOB_TRAVEL + KNOB_SIZE, TRACK_WIDTH, "knob travel");
        assert_near(KNOB_SIZE / 2.0, TRACK_RADIUS, "track radius");
        assert_near(
            DOT_INSET + DOT_SIZE / 2.0,
            KNOB_SIZE / 2.0,
            "dot centered in knob",
        );
    }

    #[test]
    fn press_repositions_the_round_dot_before_growing_a_mirrored_capsule() {
        let size = Size::new(px(KNOB_SIZE), px(KNOB_SIZE));
        for outer_right in [false, true] {
            let hover = dot_clip(Pointer::Hover, outer_right);
            let pressed = dot_clip(Pointer::Pressed, outer_right);
            let offset = dot_offset(Pointer::Pressed, outer_right);
            let (round, _) = hover.resolve(size);
            assert_near(round.size.width.0, 14.0, "starting width");
            assert_near(round.size.height.0, 14.0, "starting height");
            assert_near(
                round.origin.x.0 + offset,
                if outer_right { 2.0 } else { 4.0 },
                "the first press pose shifts inward while still round",
            );

            let (middle, _) = hover.lerp(&pressed, 0.5).resolve(size);
            assert_near(middle.size.width.0, 15.5, "intermediate width");
            assert_near(middle.size.height.0, 14.0, "intermediate height");

            let (capsule, _) = pressed.resolve(size);
            assert_near(capsule.size.width.0, 17.0, "finished width");
            assert_near(capsule.size.height.0, 14.0, "finished height");
            assert_near(
                capsule.origin.x.0 + offset,
                if outer_right { 0.0 } else { 3.0 },
                "final outer margin and inner edge",
            );
        }
    }

    #[test]
    fn drag_releases_at_the_inclusive_midpoint_in_both_directions() {
        for checked in [false, true] {
            let direction = if checked { -1.0 } else { 1.0 };
            let mut drag = KnobDrag::new(checked);
            assert!(!drag.moved);
            assert_eq!(drag.proposal(), None, "a tap is left to the native Toggle");
            drag.update(9.0 * direction);
            assert!(drag.moved);
            assert_eq!(drag.proposal(), None, "short drags return without a change");
            drag.update(10.0 * direction);
            assert_near(drag.preview(), 10.0, "midpoint");
            assert_eq!(drag.proposal(), Some(!checked));
            drag.update(0.0);
            assert!(drag.moved, "returning to the origin is still a drag");
            assert_eq!(drag.proposal(), None);
        }
    }

    #[test]
    fn drag_clamps_the_preview_without_losing_overtravel() {
        for checked in [false, true] {
            let mut drag = KnobDrag::new(checked);
            let direction = if checked { -1.0 } else { 1.0 };
            for distance in [30.0, 23.0] {
                drag.update(distance * direction);
                assert_near(drag.preview(), knob_endpoint(!checked), "at the far end");
            }
            drag.update(15.0 * direction);
            assert_near(
                drag.preview(),
                if checked { 5.0 } else { 15.0 },
                "retraced overtravel",
            );
            drag.update(-15.0 * direction);
            assert_near(drag.preview(), knob_endpoint(checked), "at the near end");
            assert_eq!(drag.proposal(), None);
        }
    }

    #[test]
    fn dragged_capsule_keeps_the_outer_gap_at_both_ends_in_either_state() {
        let size = Size::new(px(KNOB_SIZE), px(KNOB_SIZE));
        for checked in [false, true] {
            let (capsule, _) = dot_clip(Pointer::Pressed, checked).resolve(size);
            let local_left = capsule.origin.x.0 + dot_offset(Pointer::Pressed, checked);
            let mut drag = KnobDrag::new(checked);
            for (position, expected_left, expected_right) in
                [(-4.0, 3.0, 20.0), (10.0, 11.5, 28.5), (24.0, 20.0, 37.0)]
            {
                drag.update(position - knob_endpoint(checked));
                let left = local_left + drag.painted_translation();
                assert_near(left, expected_left, "capsule left edge");
                assert_near(
                    left + capsule.size.width.0,
                    expected_right,
                    "capsule right edge",
                );
            }
        }
    }

    #[test]
    fn high_contrast_uses_the_system_brushes() {
        let palette = FluentTheme::system().with_high_contrast_preview().palette();
        assert_eq!(
            track_skin(palette, false, Pointer::Rest, false).stroke,
            palette.ink
        );
        assert_eq!(
            track_skin(palette, true, Pointer::Rest, false).fill,
            palette.action
        );
        let disabled_on = track_skin(palette, true, Pointer::Pressed, true);
        assert_eq!(disabled_on.fill, palette.surface);
        assert_eq!(disabled_on.stroke, palette.disabled_text);
        assert_eq!(dot_color(palette, true, false), palette.on_accent);
    }
}
