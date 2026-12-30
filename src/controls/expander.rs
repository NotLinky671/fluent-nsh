//! WinUI's `Expander`: a 48 DIP header with a 32 DIP chevron button that
//! reveals a card-like content surface. The template, tokens and motion come
//! from `Expander.xaml` and `Expander_themeresources.xaml`; the chevron uses
//! the real `AnimatedChevronUpDownSmallVisualSource` timeline.
//!
//! The header is the only toggle target and sits in the focus group of the
//! wrapper, which carries the Expander's accessible name and
//! `ExpandCollapse` state. Expanding shows the content at its full height and
//! slides it over 333 ms with the template's spline; collapsing slides it out
//! over 167 ms and hides the row afterwards (167 ms down, 200 ms up), exactly
//! like the `ExpandDown`/`CollapseUp`/`ExpandUp`/`CollapseDown` storyboards.

use std::rc::Rc;

use nsh_core::{
    AccessibilityActionDef, KeyCapture, KeyEvent, TouchEvent, TouchPhase,
    element::{ImageSrc, View, element_ref, svg, watch_measure},
    keymap::Key,
    prelude::*,
};

mod chevron;
#[cfg(test)]
mod tests;

use super::interaction::{activation_key, button_activation_keys, focus};
use crate::theme::{FluentTheme, Palette, edge, veil};

/// `FlyoutThemeMinWidth`, the Expander's `MinWidth`.
const MIN_WIDTH: f32 = 96.0;
/// `ExpanderMinHeight`: the header's and the content's minimum height.
const MIN_HEIGHT: f32 = 48.0;
/// `ControlCornerRadius`.
const CORNER_RADIUS: f32 = 4.0;
/// `ExpanderHeaderPadding`'s left edge, `(16, 0, 0, 0)`.
const HEADER_PAD_START: f32 = 16.0;
/// `ExpanderChevronButtonSize`.
const CHEVRON_BUTTON_SIZE: f32 = 32.0;
/// `ExpanderChevronGlyphSize`.
const CHEVRON_GLYPH_SIZE: f32 = 12.0;
/// `ExpanderChevronMargin`, `(20, 0, 8, 0)`.
const CHEVRON_MARGIN_START: f32 = 20.0;
const CHEVRON_MARGIN_END: f32 = 8.0;
/// `ExpanderContentPadding`, `16` on all sides.
const CONTENT_PAD: f32 = 16.0;
/// `ExpandDown`/`ExpandUp`: 333 ms on `KeySpline="0,0,0,1"`.
const EXPAND_MS: f32 = 333.0;
/// `CollapseUp`/`CollapseDown`: the translate takes 167 ms on
/// `KeySpline="1,1,0,1"`.
const COLLAPSE_MS: f32 = 167.0;
/// `CollapseUp` hides the content at 167 ms; `CollapseDown` holds it until
/// 200 ms before hiding.
const COLLAPSE_UP_HIDE_MS: f32 = 200.0;
const EXPAND_CURVE: Easing = Easing::Bezier(0.0, 0.0, 0.0, 1.0);
const COLLAPSE_CURVE: Easing = Easing::Bezier(1.0, 1.0, 0.0, 1.0);

/// `CardBackgroundFillColorDefault` (`ExpanderHeaderBackground`), #B3FFFFFF
/// over the light page and #0DFFFFFF over the dark page.
const HEADER_FILL: AdaptiveColor = edge(veil(179.0 / 255.0), veil(13.0 / 255.0));

/// `CardBackgroundFillColorSecondary` (`ExpanderContentBackground`):
/// #80F6F6F6 in light and #08FFFFFF in dark.
const CONTENT_FILL: AdaptiveColor = AdaptiveColor {
    light: Hsla {
        h: 0.0,
        s: 0.0,
        l: 246.0 / 255.0,
        a: 128.0 / 255.0,
    },
    dark: veil(8.0 / 255.0),
};

const EXPANDER_GROUP: &str = "fluent-expander";

/// WinUI `Expander.ExpandDirection`: where the content appears relative to
/// the header. `Down` puts the content under the header; `Up` puts it above
/// it and starts the chevron pointing up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExpandDirection {
    /// The content appears beneath the header (the default).
    #[default]
    Down,
    /// The content appears above the header.
    Up,
}

/// `Expander`'s properties beyond `Header`, `IsExpanded` and `Content`.
///
/// The direction is read when the expander is built: it decides the column
/// order and the chevron's On/Off meaning, like an orientation.
#[derive(Clone, Copy, Debug)]
pub struct ExpanderSettings {
    /// `ExpandDirection`.
    pub expand_direction: Prop<ExpandDirection>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
}

impl Default for ExpanderSettings {
    fn default() -> Self {
        Self {
            expand_direction: Prop::from(ExpandDirection::Down),
            disabled: Prop::from(false),
        }
    }
}

impl ExpanderSettings {
    /// WinUI's defaults: expansion downwards, enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// `ExpandDirection`.
    pub fn expand_direction(mut self, direction: impl Into<Prop<ExpandDirection>>) -> Self {
        self.expand_direction = direction.into();
        self
    }

    /// `ExpandDirection="Up"`.
    pub fn up(self) -> Self {
        self.expand_direction(ExpandDirection::Up)
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

/// The pointer/press state of the header, after the checked value. Disabled
/// wins over hover and press, as in WinUI's `CommonStates`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Interaction {
    Normal,
    Hover,
    Pressed,
    Disabled,
}

#[derive(Clone, Copy)]
struct HeaderLook {
    foreground: AdaptiveColor,
    border: AdaptiveColor,
    chevron_background: AdaptiveColor,
    chevron_border: AdaptiveColor,
}

fn header_look(palette: Palette, interaction: Interaction) -> HeaderLook {
    let high_contrast = palette.high_contrast;
    if high_contrast {
        match interaction {
            Interaction::Disabled => HeaderLook {
                foreground: palette.disabled_text,
                border: palette.disabled_text,
                chevron_background: palette.control_fill,
                chevron_border: palette.disabled_text,
            },
            Interaction::Hover | Interaction::Pressed => HeaderLook {
                foreground: palette.action,
                border: palette.action,
                chevron_background: AdaptiveColor::TRANSPARENT,
                chevron_border: palette.action,
            },
            Interaction::Normal => HeaderLook {
                foreground: palette.ink,
                border: palette.ink,
                chevron_background: palette.control_fill,
                chevron_border: palette.ink,
            },
        }
    } else {
        match interaction {
            Interaction::Disabled => HeaderLook {
                foreground: palette.disabled_text,
                border: palette.section_border,
                chevron_background: AdaptiveColor::TRANSPARENT,
                chevron_border: AdaptiveColor::TRANSPARENT,
            },
            Interaction::Hover => HeaderLook {
                foreground: palette.ink,
                border: palette.section_border,
                chevron_background: palette.subtle_fill_hover,
                chevron_border: AdaptiveColor::TRANSPARENT,
            },
            Interaction::Pressed => HeaderLook {
                foreground: palette.ink,
                border: palette.section_border,
                chevron_background: palette.subtle_fill_pressed,
                chevron_border: AdaptiveColor::TRANSPARENT,
            },
            Interaction::Normal => HeaderLook {
                foreground: palette.ink,
                border: palette.section_border,
                chevron_background: AdaptiveColor::TRANSPARENT,
                chevron_border: AdaptiveColor::TRANSPARENT,
            },
        }
    }
}

fn header_background(palette: Palette) -> AdaptiveColor {
    if palette.high_contrast {
        palette.control_fill
    } else {
        HEADER_FILL
    }
}

fn content_background(palette: Palette) -> AdaptiveColor {
    if palette.high_contrast {
        palette.surface
    } else {
        CONTENT_FILL
    }
}

fn content_border(palette: Palette) -> AdaptiveColor {
    if palette.high_contrast {
        palette.ink
    } else {
        palette.section_border
    }
}

/// The content slide's `expanded` value and cancellation generation. The
/// effect starts a new animation per change; the generation keeps an older
/// completion from hiding content the new state still wants visible.
struct SlideState {
    expanded: bool,
    generation: u64,
}

/// The template storyboard for a content height change: the keyframes and
/// total duration. `distance` is the content's measured height; collapsing
/// down hides at 167 ms, collapsing up holds the last 33 ms until 200 ms.
struct SlidePlan {
    keyframes: Vec<Keyframe>,
    duration_ms: f32,
}

fn slide_plan(expanding: bool, up: bool, distance: f32) -> SlidePlan {
    if expanding {
        let start = if up { distance } else { -distance };
        SlidePlan {
            keyframes: vec![
                Keyframe::at(0.0, start).ease(EXPAND_CURVE),
                Keyframe::at(1.0, 0.0),
            ],
            duration_ms: EXPAND_MS,
        }
    } else {
        let target = if up { distance } else { -distance };
        let duration_ms = if up { COLLAPSE_UP_HIDE_MS } else { COLLAPSE_MS };
        let keyframes = if up {
            vec![
                Keyframe::at(0.0, 0.0).ease(COLLAPSE_CURVE),
                // `CollapseDown` reaches the full offset at 167 ms and
                // holds it until its Visibility keyframe at 200 ms.
                Keyframe::at(COLLAPSE_MS / COLLAPSE_UP_HIDE_MS, target),
                Keyframe::at(1.0, target),
            ]
        } else {
            vec![
                Keyframe::at(0.0, 0.0).ease(COLLAPSE_CURVE),
                Keyframe::at(1.0, target),
            ]
        };
        SlidePlan {
            keyframes,
            duration_ms,
        }
    }
}

/// A WinUI `Expander`: `header` is the header text and the accessible name;
/// `is_expanded` is the value the control shows, and `change` proposes the
/// next one while the caller owns it. The content stays mounted while
/// collapsed (hidden and out of flow), so its height is known before the
/// first expansion and its controls keep their state across a collapse.
///
/// `content` is laid out below the header (or above it with
/// [`ExpanderSettings::up`]) inside the content card's padding. The chevron
/// plays WinUI's AnimatedIcon transitions; reduced motion cuts to each
/// state's pose.
pub fn fluent_expander(
    header: impl Into<Prop<Option<SharedString>>>,
    is_expanded: impl Into<Prop<bool>>,
    settings: ExpanderSettings,
    change: impl Fn(bool) + 'static,
    content: impl IntoElement,
) -> View {
    let header = header.into();
    let name = Prop::bind(move || header.get());
    let header_text = text(move || header.get().unwrap_or_default())
        .text_size(px(14.0))
        .line_height(px(20.0))
        .whitespace_normal()
        .accessibility_elements_hidden(true);
    shell(
        FluentTheme::current(),
        name,
        header_text,
        is_expanded.into(),
        settings,
        Rc::new(change),
        content,
    )
}

/// [`fluent_expander`] with custom header content. The header visual is
/// hidden from assistive technology (the wrapper is the button), so supply
/// its accessible name through `accessibility_label` when the header does
/// not already match the content or when an explicit name is desired.
pub fn fluent_expander_with_header(
    accessibility_label: impl Into<Prop<Option<SharedString>>>,
    header: impl IntoElement,
    is_expanded: impl Into<Prop<bool>>,
    settings: ExpanderSettings,
    change: impl Fn(bool) + 'static,
    content: impl IntoElement,
) -> View {
    shell(
        FluentTheme::current(),
        accessibility_label.into(),
        header,
        is_expanded.into(),
        settings,
        Rc::new(change),
        content,
    )
}

fn shell(
    theme: FluentTheme,
    name: Prop<Option<SharedString>>,
    header_content: impl IntoElement,
    is_expanded: Prop<bool>,
    settings: ExpanderSettings,
    change: Rc<dyn Fn(bool)>,
    content: impl IntoElement,
) -> View {
    let palette = theme.palette;
    let direction = settings.expand_direction.get_untracked();
    let up = direction == ExpandDirection::Up;
    let disabled = settings.disabled;
    let initial_expanded = is_expanded.get_untracked();
    let reduced_motion = theme.reduced_motion();

    let hovered = signal(false);
    let down = signal(false);
    let focused = signal(false);
    let pending_key = signal(None::<Key>);
    effect(move || {
        if disabled.get() {
            if down.get_untracked() {
                down.set(false);
            }
            if hovered.get_untracked() {
                hovered.set(false);
            }
            if pending_key.get_untracked().is_some() {
                pending_key.set(None);
            }
        }
    });

    let interaction = move || {
        if disabled.get() {
            Interaction::Disabled
        } else if down.get() || pending_key.get().is_some() {
            Interaction::Pressed
        } else if hovered.get() {
            Interaction::Hover
        } else {
            Interaction::Normal
        }
    };

    let propose: Rc<dyn Fn(bool)> = {
        let change = Rc::clone(&change);
        Rc::new(move |next| {
            if disabled.get_untracked() || next == is_expanded.get_untracked() {
                return;
            }
            change(next);
        })
    };
    let toggle: Rc<dyn Fn()> = {
        let propose = Rc::clone(&propose);
        Rc::new(move || {
            if disabled.get_untracked() {
                return;
            }
            propose(!is_expanded.get_untracked());
        })
    };

    let shown = signal(initial_expanded);
    let content_height = signal(0.0_f32);
    let content_shift = animated_value(0.0_f32);
    let slide = stored(SlideState {
        expanded: initial_expanded,
        generation: 0,
    });
    let owner = Owner::current();
    effect(move || {
        let expanded_now = is_expanded.get();
        let Some(id) = slide.with(|state| {
            if state.expanded == expanded_now {
                return None;
            }
            state.expanded = expanded_now;
            state.generation = state.generation.wrapping_add(1);
            Some(state.generation)
        }) else {
            return;
        };
        let distance = content_height.get_untracked();
        if expanded_now {
            shown.set(true);
            content_shift.stop();
            if reduced_motion || distance <= 0.0 {
                content_shift.set(0.0);
                return;
            }
            // Seed the start pose on the same frame the content first
            // appears: the keyframe animation applies its own value on the
            // next tick, so without this the first painted frame would show
            // the card at its final position before snapping back.
            content_shift.set(if up { distance } else { -distance });
            let plan = slide_plan(true, up, distance);
            let timing = KeyframeTiming::new(plan.duration_ms).easing(Easing::Linear);
            let end = content_shift.keyframes(plan.keyframes, timing);
            owner.run(|| {
                spawn(async move {
                    let _ = end.await;
                });
            });
        } else {
            content_shift.stop();
            if reduced_motion || distance <= 0.0 {
                content_shift.set(0.0);
                shown.set(false);
                return;
            }
            content_shift.set(0.0);
            let plan = slide_plan(false, up, distance);
            let timing = KeyframeTiming::new(plan.duration_ms).easing(Easing::Linear);
            let end = content_shift.keyframes(plan.keyframes, timing);
            owner.run(|| {
                spawn(async move {
                    if !end.await {
                        return;
                    }
                    let current = slide.with(|state| state.generation == id && !state.expanded);
                    if current {
                        shown.set(false);
                    }
                });
            });
        }
    });

    let control_ref = element_ref();
    let content_ref = element_ref();
    watch_measure(
        move || content_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            let height = measurement.frame.size.height.0;
            if (content_height.get_untracked() - height).abs() > 0.05 {
                content_height.set(height);
            }
        },
    );

    let initial_chevron = chevron::state_for(direction, initial_expanded, Interaction::Normal);
    let motion = chevron::ChevronMotion::new(reduced_motion, initial_chevron);
    effect(move || {
        let target = chevron::state_for(direction, is_expanded.get(), interaction());
        motion.update(target);
    });

    let look = move || header_look(palette, interaction());
    let header_stroke = if palette.high_contrast { 2.0 } else { 1.0 };
    let chevron_stroke = if palette.high_contrast { 2.0 } else { 0.0 };

    let header_column = view()
        .flex_1()
        .min_w(px(0.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(header_content);

    let chevron_icon = view()
        .size(px(CHEVRON_GLYPH_SIZE))
        .flex_none()
        .text_color(move || look().foreground)
        .bind_translate_x(&motion.offset_x)
        .bind_translate_y(&motion.offset_y)
        .bind_rotate(&motion.rotation)
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(svg(ImageSrc::svg_markup(chevron::CHEVRON_ICON)).size_full());

    let chevron_box = view()
        .size(px(CHEVRON_BUTTON_SIZE))
        .ml(px(CHEVRON_MARGIN_START))
        .mr(px(CHEVRON_MARGIN_END))
        .flex_none()
        .rounded(px(CORNER_RADIUS))
        .border(px(chevron_stroke))
        .border_color(move || look().chevron_border)
        .bg(move || look().chevron_background)
        .items_center()
        .justify_center()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(chevron_icon);

    let toggle_press = Rc::clone(&toggle);
    let header = view()
        .flex_row()
        .items_center()
        .min_h(px(MIN_HEIGHT))
        .pl(px(HEADER_PAD_START))
        .bg(header_background(palette))
        .border(px(header_stroke))
        .border_color(move || look().border)
        .rounded_tl(move || {
            px(if up && is_expanded.get() {
                0.0
            } else {
                CORNER_RADIUS
            })
        })
        .rounded_tr(move || {
            px(if up && is_expanded.get() {
                0.0
            } else {
                CORNER_RADIUS
            })
        })
        .rounded_bl(move || {
            px(if !up && is_expanded.get() {
                0.0
            } else {
                CORNER_RADIUS
            })
        })
        .rounded_br(move || {
            px(if !up && is_expanded.get() {
                0.0
            } else {
                CORNER_RADIUS
            })
        })
        .text_color(move || look().foreground)
        .disabled(disabled)
        .accessibility_elements_hidden(true)
        .group_focus_visible_named(EXPANDER_GROUP, move |style| focus(style, palette))
        .on_mouse_enter(move |_: &MouseEvent| {
            if !disabled.get_untracked() {
                hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            down.set(false);
        })
        .on_press_down(move || {
            if disabled.get_untracked() {
                return;
            }
            down.set(true);
            control_ref.focus();
        })
        .on_press_up(move || down.set(false))
        .on_press(move || {
            down.set(false);
            toggle_press();
        })
        .on_touch(move |event: &TouchEvent| {
            if event.phase == TouchPhase::Cancel {
                down.set(false);
            }
        })
        .child(header_column)
        .child(chevron_box);

    let content_view = {
        let mut view = view()
            .flex_col()
            .items_start()
            .w_full()
            .flex_shrink(0.0)
            .min_h(px(MIN_HEIGHT))
            .p(px(CONTENT_PAD))
            .bg(content_background(palette))
            .border_l(px(1.0))
            .border_r(px(1.0))
            .border_t(px(if up { 1.0 } else { 0.0 }))
            .border_b(px(if up { 0.0 } else { 1.0 }))
            .border_color(content_border(palette))
            .bind_translate_y(&content_shift)
            .element_ref(&content_ref)
            .child(content);
        view = if up {
            view.rounded_tl(px(CORNER_RADIUS))
                .rounded_tr(px(CORNER_RADIUS))
        } else {
            view.rounded_bl(px(CORNER_RADIUS))
                .rounded_br(px(CORNER_RADIUS))
        };
        view
    };

    let content_wrapper = view()
        .flex_col()
        .flex_shrink(0.0)
        .overflow_hidden()
        .accessibility_elements_hidden(move || !shown.get())
        .style_when(
            move || !shown.get(),
            |style| {
                style
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .invisible()
            },
        )
        .child(content_view);

    let mut root = view()
        .relative()
        .flex_col()
        .min_w(px(MIN_WIDTH))
        .text_color(move || palette.ink)
        .role(AccessibilityRole::Button)
        .optional_label(name)
        .accessibility_state(move || AccessibilityState {
            expanded: Some(is_expanded.get()),
            ..Default::default()
        })
        .accessibility_actions(move || {
            if disabled.get() {
                return Vec::new();
            }
            vec![
                AccessibilityActionDef {
                    name: "activate".into(),
                    label: None,
                },
                AccessibilityActionDef {
                    name: "expand".into(),
                    label: None,
                },
                AccessibilityActionDef {
                    name: "collapse".into(),
                    label: None,
                },
            ]
        })
        .on_accessibility_action({
            let toggle = Rc::clone(&toggle);
            let propose = Rc::clone(&propose);
            move |action: &str| match action {
                "activate" => toggle(),
                "expand" => propose(true),
                "collapse" => propose(false),
                _ => {}
            }
        })
        .disabled(disabled)
        .focusable(move || !disabled.get())
        .group_named(EXPANDER_GROUP)
        .capture_keys(KeyCapture::keys(button_activation_keys()))
        .on_focus(move || focused.set(true))
        .on_key_down(move |event: &KeyEvent| {
            if event.repeat || disabled.get_untracked() || !focused.get_untracked() {
                return;
            }
            if event.default_prevented
                && pending_key.get_untracked().is_none()
                && let Some(key) = activation_key(event)
            {
                pending_key.set(Some(key));
            }
        })
        .on_key_up({
            let toggle = Rc::clone(&toggle);
            move |event: &KeyEvent| {
                if !focused.get_untracked() {
                    pending_key.set(None);
                    return;
                }
                if let Some(key) = activation_key(event)
                    && pending_key.get_untracked() == Some(key)
                {
                    pending_key.set(None);
                    toggle();
                }
            }
        })
        .on_blur(move || {
            focused.set(false);
            pending_key.set(None);
        })
        .element_ref(&control_ref);

    root = if up {
        root.child(content_wrapper).child(header)
    } else {
        root.child(header).child(content_wrapper)
    };
    root
}
