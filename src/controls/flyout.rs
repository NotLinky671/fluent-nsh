//! WinUI's `Flyout`: arbitrary content in a light-dismiss flyout anchored to a
//! trigger, styled as a `FlyoutPresenter`.
//!
//! The presenter follows `FlyoutPresenter_themeresources.xaml` (8 DIP radius,
//! 1 DIP / 2 DIP high-contrast `SurfaceStrokeColorFlyout` border, 16/15/16/17
//! content padding, 96–456 DIP width, 40–758 DIP height). Opening and closing
//! use WinUI's `PopupThemeTransition`: a 50 DIP slide from the placed side over
//! 367 ms with `cubic-bezier(0.1,0.9,0.2,1.0)`, a linear 83 ms fade in delayed
//! by 83 ms, and a linear 83 ms fade out that holds translation at zero.

use std::rc::Rc;

use nsh_core::{
    element::{AnyElement, ElementRef, after_render, element_ref, overlay},
    prelude::*,
};

use super::menu_state::menu_state;
use crate::{FluentTheme, material::ACRYLIC_FALLBACK};

/// WinUI's `PopupThemeTransition` for a flyout: slide 50 DIP, fade in after an
/// 83 ms hold, and fade out in 83 ms.
const SHOW_TRANSLATE_MS: f32 = 367.0;
const SHOW_OPACITY_MS: f32 = 83.0;
const SHOW_OPACITY_DELAY_MS: u64 = 83;
const HIDE_OPACITY_MS: f32 = 83.0;
const TRANSLATE_DISTANCE: f32 = 50.0;
const SHOW_CURVE: Easing = Easing::Bezier(0.1, 0.9, 0.2, 1.0);

/// `FlyoutBase`'s `FlyoutMargin` / the gap between the trigger and the flyout.
const FLYOUT_GAP: f32 = 4.0;
const FLYOUT_MARGIN: f32 = 4.0;
/// `OverlayCornerRadius`.
const FLYOUT_RADIUS: f32 = 8.0;
const FLYOUT_SHADOW_DEPTH: f32 = 32.0;
/// `FlyoutContentPadding` = 16,15,16,17.
const CONTENT_PADDING_LEFT: f32 = 16.0;
const CONTENT_PADDING_TOP: f32 = 15.0;
const CONTENT_PADDING_RIGHT: f32 = 16.0;
const CONTENT_PADDING_BOTTOM: f32 = 17.0;
/// `FlyoutThemeMinWidth`, `FlyoutThemeMaxWidth`, `FlyoutThemeMinHeight`,
/// `FlyoutThemeMaxHeight`.
const PRESENTER_MIN_WIDTH: f32 = 96.0;
const PRESENTER_MAX_WIDTH: f32 = 456.0;
const PRESENTER_MIN_HEIGHT: f32 = 40.0;
const PRESENTER_MAX_HEIGHT: f32 = 758.0;

#[cfg(test)]
mod tests;

/// WinUI's `FlyoutPlacementMode`, the 13 sides and edge alignments a flyout can
/// be placed on. The default is [`Top`](Self::Top), as in `FlyoutBase`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlyoutPlacementMode {
    /// Above the trigger, horizontally centered (the default).
    #[default]
    Top,
    /// Below the trigger, horizontally centered.
    Bottom,
    /// Left of the trigger, vertically centered.
    Left,
    /// Right of the trigger, vertically centered.
    Right,
    /// Centered in the window, filling it up to the presenter's maximum size.
    Full,
    /// Above the trigger, flush with its left edge.
    TopEdgeAlignedLeft,
    /// Above the trigger, flush with its right edge.
    TopEdgeAlignedRight,
    /// Below the trigger, flush with its left edge.
    BottomEdgeAlignedLeft,
    /// Below the trigger, flush with its right edge.
    BottomEdgeAlignedRight,
    /// Left of the trigger, flush with its top edge.
    LeftEdgeAlignedTop,
    /// Left of the trigger, flush with its bottom edge.
    LeftEdgeAlignedBottom,
    /// Right of the trigger, flush with its top edge.
    RightEdgeAlignedTop,
    /// Right of the trigger, flush with its bottom edge.
    RightEdgeAlignedBottom,
}

/// Which axis `PopupThemeTransition` slides along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SlideAxis {
    X,
    Y,
}

impl FlyoutPlacementMode {
    /// The major side of the placement; `None` for [`Full`](Self::Full).
    pub(crate) const fn side(self) -> Option<Placement> {
        match self {
            Self::Top | Self::TopEdgeAlignedLeft | Self::TopEdgeAlignedRight => {
                Some(Placement::Top)
            }
            Self::Bottom | Self::BottomEdgeAlignedLeft | Self::BottomEdgeAlignedRight => {
                Some(Placement::Bottom)
            }
            Self::Left | Self::LeftEdgeAlignedTop | Self::LeftEdgeAlignedBottom => {
                Some(Placement::Left)
            }
            Self::Right | Self::RightEdgeAlignedTop | Self::RightEdgeAlignedBottom => {
                Some(Placement::Right)
            }
            Self::Full => None,
        }
    }

    /// How the flyout lines up with the trigger along its major side.
    pub(crate) const fn align(self) -> Align {
        match self {
            Self::TopEdgeAlignedLeft
            | Self::BottomEdgeAlignedLeft
            | Self::LeftEdgeAlignedTop
            | Self::RightEdgeAlignedTop => Align::Start,
            Self::TopEdgeAlignedRight
            | Self::BottomEdgeAlignedRight
            | Self::LeftEdgeAlignedBottom
            | Self::RightEdgeAlignedBottom => Align::End,
            _ => Align::Center,
        }
    }

    /// The anchored placement pair, or `None` for the window-filling
    /// [`Full`](Self::Full) mode.
    pub(crate) const fn target(self) -> Option<(Placement, Align)> {
        match self.side() {
            Some(side) => Some((side, self.align())),
            None => None,
        }
    }

    /// `PopupThemeTransition`'s starting offset for the placed side.
    #[cfg(test)]
    pub(crate) const fn entrance_offset(self) -> Option<(SlideAxis, f32)> {
        match self.side() {
            Some(side) => Some(offset_for(side)),
            None => None,
        }
    }
}

/// WinUI's `FromVerticalOffset` / `FromHorizontalOffset` by major placement:
/// Top `+50`, Bottom `-50`, Left `+50`, Right `-50`.
pub(crate) const fn offset_for(side: Placement) -> (SlideAxis, f32) {
    match side {
        Placement::Top => (SlideAxis::Y, TRANSLATE_DISTANCE),
        Placement::Bottom => (SlideAxis::Y, -TRANSLATE_DISTANCE),
        Placement::Left => (SlideAxis::X, TRANSLATE_DISTANCE),
        Placement::Right => (SlideAxis::X, -TRANSLATE_DISTANCE),
    }
}

/// Properties of a [`fluent_flyout`] beyond its trigger and content.
#[derive(Clone, Copy)]
pub struct FlyoutSettings {
    /// `FlyoutBase.Placement`. Defaults to [`FlyoutPlacementMode::Top`].
    pub placement: Prop<FlyoutPlacementMode>,
    /// `AreOpenCloseAnimationsEnabled`. Defaults to `true`; reduced motion
    /// still disables the entrance and exit animations.
    pub animations_enabled: Prop<bool>,
}

impl Default for FlyoutSettings {
    fn default() -> Self {
        Self {
            placement: Prop::from(FlyoutPlacementMode::Top),
            animations_enabled: Prop::from(true),
        }
    }
}

impl FlyoutSettings {
    /// WinUI's defaults: placement `Top`, animations enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// `FlyoutBase.Placement`.
    pub fn placement(mut self, placement: impl Into<Prop<FlyoutPlacementMode>>) -> Self {
        self.placement = placement.into();
        self
    }

    /// `AreOpenCloseAnimationsEnabled`.
    pub fn animations_enabled(mut self, enabled: impl Into<Prop<bool>>) -> Self {
        self.animations_enabled = enabled.into();
        self
    }
}

/// A handle to an open flyout, given to the content factory.
///
/// `close` and `open` request the same controlled/uncontrolled transition as
/// the trigger; `is_open` reads the current state reactively. `focus_on_open`
/// registers the control that takes keyboard focus after the flyout mounts,
/// matching `FlyoutBase` focusing the presenter's first focusable child.
#[derive(Clone, Copy)]
pub struct FlyoutHandle {
    visible: Memo<bool>,
    change: Stored<Rc<dyn Fn(bool)>>,
    initial_focus: Signal<Option<ElementRef>>,
}

impl FlyoutHandle {
    /// Request closing the flyout.
    pub fn close(self) {
        self.change.with(|change| change(false));
    }

    /// Request opening the flyout.
    pub fn open(self) {
        self.change.with(|change| change(true));
    }

    /// Request the opposite of the current open state.
    pub fn toggle(self) {
        let open = untracked(|| self.visible.get());
        self.change.with(|change| change(!open));
    }

    /// Whether the flyout is open. Reads reactively; use it in view bindings.
    pub fn is_open(self) -> bool {
        self.visible.get()
    }

    /// Focus `target` after the flyout opens. Call while building the content
    /// with an [`ElementRef`] attached to the first focusable control. The
    /// first call for an open flyout wins; later rebuilds of the content do
    /// not pull focus back.
    pub fn focus_on_open(self, target: &ElementRef) {
        if untracked(|| self.initial_focus.get()).is_some() {
            return;
        }
        self.initial_focus.set(Some(*target));
    }
}

/// A WinUI `Flyout` attached to `trigger`.
///
/// The trigger is wrapped with the button-style activation and accessibility
/// state (`has_popup`, `expanded`): pressing it opens the flyout, pressing it
/// again closes it. The flyout is uncontrolled and starts closed. `content`
/// builds the presenter content with a [`FlyoutHandle`] for closing it or
/// registering the control focused on open. `settings` selects placement and
/// whether open/close animations are enabled.
///
/// Light dismiss closes on a press outside the flyout or its trigger, and on
/// Escape or the system back action; focus returns to the trigger.
pub fn fluent_flyout<C>(
    trigger: nsh_base::ButtonElement,
    content: impl Fn(FlyoutHandle) -> C + 'static,
    settings: FlyoutSettings,
) -> impl IntoElement
where
    C: IntoElement + 'static,
{
    fluent_flyout_with_open(trigger, content, settings, None, false, |_| {})
}

/// [`fluent_flyout`] with controlled or initially open state, like the menu
/// buttons.
///
/// `open` is the controlled value; requests that differ call
/// `on_open_change` first, and `None` lets the flyout keep its own state.
/// `default_open` initializes the uncontrolled state only once.
pub fn fluent_flyout_with_open<C>(
    trigger: nsh_base::ButtonElement,
    content: impl Fn(FlyoutHandle) -> C + 'static,
    settings: FlyoutSettings,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
) -> impl IntoElement
where
    C: IntoElement + 'static,
{
    let theme = FluentTheme::current();
    let p = theme.palette();
    let (is_open, change) = menu_state(
        open.into(),
        default_open,
        Prop::from(false),
        Rc::new(on_open_change),
    );
    let change_handle: Rc<dyn Fn(bool)> = Rc::new(change);
    let initial_focus = signal_with(None::<ElementRef>, SignalEquals::Never);
    let handle = FlyoutHandle {
        visible: is_open,
        change: stored(change_handle),
        initial_focus,
    };
    let content: Rc<dyn Fn(FlyoutHandle) -> AnyElement> =
        Rc::new(move |handle| content(handle).into_element());

    let anchor = element_ref();
    let flyout_ref = element_ref();

    // `when` reads `mounted` instead of `is_open || closing`: user effects run
    // after region bindings, so setting `closing` in the effect below would
    // leave one commit with both false and unmount the live overlay before
    // remounting it for the fade (a visible window blink on every close).
    let mounted = signal(is_open.get_untracked());
    let closing = signal(false);
    let positioned = signal(false);
    let x = animated_value(0.0);
    let y = animated_value(0.0);
    let opacity = animated_value(0.0);
    let generation = signal(0u64);
    let was_open = signal(false);

    effect(move || {
        let open = is_open.get();
        let was = was_open.get_untracked();
        if open == was {
            return;
        }
        was_open.set(open);
        let animate =
            !untracked(|| theme.reduced_motion() || !settings.animations_enabled.get_untracked());
        let id = generation.get_untracked().wrapping_add(1);
        generation.set(id);
        if open {
            let was_closing = closing.get_untracked();
            if was_closing {
                // The content stayed mounted through the exit fade: return
                // keyboard focus to the control it registered for this open.
                if let Some(target) = handle.initial_focus.get_untracked() {
                    after_answer(move || target.focus());
                }
            } else {
                handle.initial_focus.set(None);
            }
            mounted.set(true);
            closing.set(false);
            x.stop();
            y.stop();
            opacity.stop();
            anchor.focus_back_origin();
            if !animate {
                x.set(0.0);
                y.set(0.0);
                opacity.set(1.0);
                positioned.set(true);
            } else if was_closing {
                // PopupThemeTransition interrupted while hiding: continue
                // from the live values towards the shown state.
                x.timing(0.0, SHOW_TRANSLATE_MS, SHOW_CURVE);
                y.timing(0.0, SHOW_TRANSLATE_MS, SHOW_CURVE);
                opacity.timing(1.0, SHOW_OPACITY_MS, Easing::Linear);
            } else {
                positioned.set(false);
                x.set(0.0);
                y.set(0.0);
                opacity.set(0.0);
            }
        } else {
            x.stop();
            y.stop();
            if !animate {
                // Keep the overlay mounted through this commit so focus can
                // return from it; the next commit unmounts it.
                closing.set(true);
                after_render(move || {
                    anchor.focus_back(flyout_ref);
                    closing.set(false);
                    positioned.set(false);
                    mounted.set(false);
                    x.set(0.0);
                    y.set(0.0);
                    opacity.set(0.0);
                });
            } else {
                // PopupThemeTransition's hide storyboard holds translation at
                // zero: an interrupted slide settles before the fade.
                x.set(0.0);
                y.set(0.0);
                closing.set(true);
                let end = opacity.timing(0.0, HIDE_OPACITY_MS, Easing::Linear);
                after_render(move || anchor.focus_back(flyout_ref));
                spawn(async move {
                    if end.await && generation.get_untracked() == id && closing.get_untracked() {
                        closing.set(false);
                        positioned.set(false);
                        mounted.set(false);
                        x.set(0.0);
                        y.set(0.0);
                        opacity.set(0.0);
                    }
                });
            }
        }
    });

    // Content registers its first focusable control while the overlay is
    // built; focus it once that commit has mounted the popup.
    effect(move || {
        if let Some(target) = initial_focus.get() {
            after_answer(move || target.focus());
        }
    });

    // Turning reduced motion or disabling animations while open or closing
    // snaps to the end state.
    effect(move || {
        if !theme.reduced_motion() && settings.animations_enabled.get() {
            return;
        }
        let id = generation.get_untracked().wrapping_add(1);
        generation.set(id);
        x.stop();
        y.stop();
        opacity.stop();
        if is_open.get_untracked() {
            mounted.set(true);
            closing.set(false);
            positioned.set(true);
            x.set(0.0);
            y.set(0.0);
            opacity.set(1.0);
        } else if closing.get_untracked() {
            closing.set(false);
            positioned.set(false);
            mounted.set(false);
            x.set(0.0);
            y.set(0.0);
            opacity.set(0.0);
        }
    });

    // The first placement after mounting starts the entrance from that side's
    // PopupThemeTransition offset. `None` is the Full placement (no slide).
    let start_show = move |placement: Option<Placement>| {
        if positioned.get_untracked() {
            return;
        }
        positioned.set(true);
        if closing.get_untracked() || !is_open.get_untracked() {
            return;
        }
        let id = generation.get_untracked();
        if untracked(|| theme.reduced_motion() || !settings.animations_enabled.get_untracked()) {
            x.set(0.0);
            y.set(0.0);
            opacity.set(1.0);
            return;
        }
        x.set(0.0);
        y.set(0.0);
        if let Some(side) = placement {
            let (axis, offset) = offset_for(side);
            match axis {
                SlideAxis::X => x.set(offset),
                SlideAxis::Y => y.set(offset),
            }
        }
        opacity.set(0.0);
        // Both animations start from the same frame: the slide immediately,
        // the fade after WinUI's 83 ms hold.
        request_animation_frame(move |_| {
            if generation.get_untracked() == id
                && is_open.get_untracked()
                && !closing.get_untracked()
            {
                x.timing(0.0, SHOW_TRANSLATE_MS, SHOW_CURVE);
                y.timing(0.0, SHOW_TRANSLATE_MS, SHOW_CURVE);
                opacity.timing_with(
                    1.0,
                    Timing {
                        duration_ms: SHOW_OPACITY_MS,
                        easing: Easing::Linear,
                        delay_ms: SHOW_OPACITY_DELAY_MS as f32,
                        frame_rate: None,
                    },
                );
            }
        });
    };

    let border = if p.high_contrast { 2.0 } else { 1.0 };
    let expanded: Prop<Option<bool>> = computed(move || Some(is_open.get())).into();
    let trigger = trigger
        .element_ref(&anchor)
        .expanded(expanded)
        .has_popup(true)
        .on_press(move || change(!untracked(|| is_open.get())));

    view().child(trigger).child(when(
        move || mounted.get(),
        move || {
            let full = settings.placement.get() == FlyoutPlacementMode::Full;
            let content = content(handle);
            let mut presenter = view()
                .flex_col()
                .min_w(px(PRESENTER_MIN_WIDTH))
                .max_w(px(PRESENTER_MAX_WIDTH))
                .min_h(px(PRESENTER_MIN_HEIGHT))
                .max_h(px(PRESENTER_MAX_HEIGHT))
                .rounded(px(FLYOUT_RADIUS))
                .border(px(border))
                .border_color(move || p.flyout_edge())
                .bg(move || {
                    if p.high_contrast {
                        p.surface
                    } else {
                        ACRYLIC_FALLBACK
                    }
                })
                .overflow_hidden()
                .style_with(move |style| p.theme_shadow(style, FLYOUT_SHADOW_DEPTH))
                .bind_translate_x(&x)
                .bind_translate_y(&y)
                .bind_opacity(&opacity)
                .element_ref(&flyout_ref)
                .child(
                    scroll()
                        .max_h(px(PRESENTER_MAX_HEIGHT - 2.0 * border))
                        .child(
                            view()
                                .w_full()
                                .pl(px(CONTENT_PADDING_LEFT))
                                .pt(px(CONTENT_PADDING_TOP))
                                .pr(px(CONTENT_PADDING_RIGHT))
                                .pb(px(CONTENT_PADDING_BOTTOM))
                                .child(content),
                        ),
                );
            if full {
                presenter = presenter
                    .w_full()
                    .h_full()
                    .on_layout(move |_: &Bounds<Points>| start_show(None));
                return view().child(
                    overlay()
                        .inset_0()
                        .focusable(false)
                        .closing(closing)
                        .pointer_events(move || {
                            if closing.get() {
                                PointerEvents::None
                            } else {
                                PointerEvents::Auto
                            }
                        })
                        .on_cancel(move || change(false))
                        .child(
                            view()
                                .size_full()
                                .relative()
                                .child(
                                    view()
                                        .absolute()
                                        .inset_0()
                                        .focusable(false)
                                        .accessibility_elements_hidden(true)
                                        .on_press(move || change(false)),
                                )
                                .child(
                                    view()
                                        .absolute()
                                        .inset_0()
                                        .p(px(FLYOUT_MARGIN))
                                        .items_center()
                                        .justify_center()
                                        .pointer_events(PointerEvents::BoxNone)
                                        .child(presenter),
                                ),
                        ),
                );
            }
            let mode = settings.placement.get();
            let (side, align) = mode.target().unwrap_or((Placement::Top, Align::Center));
            let shield = overlay()
                .inset_0()
                .focusable(false)
                .accessibility_elements_hidden(true)
                .closing(closing)
                .pointer_events(move || {
                    if closing.get() {
                        PointerEvents::None
                    } else {
                        PointerEvents::Auto
                    }
                })
                .on_press(move || change(false));
            view().child(shield).child(
                overlay()
                    .anchor(&anchor)
                    .placement(side)
                    .align(align)
                    .offset(px(FLYOUT_GAP))
                    .margin(px(FLYOUT_MARGIN))
                    .closing(closing)
                    .pointer_events(move || {
                        if closing.get() {
                            PointerEvents::None
                        } else {
                            PointerEvents::Auto
                        }
                    })
                    .on_press_outside(move |_: &Point<Points>| change(false))
                    .on_cancel(move || change(false))
                    .on_position(move |pos: &OverlayPosition| start_show(Some(pos.placement)))
                    .child(presenter),
            )
        },
    ))
}
