//! WinUI's `TeachingTip`: a transient tip with a tail that points at its
//! target (or sits at a preferred window edge when untargeted).
//!
//! Placement, tail geometry, light-dismiss acrylic, button visibility and the
//! expand/contract scale animations follow WinUI's `TeachingTip` template and
//! code: a 300 ms `cubic-bezier(0.1, 0.9, 0.2, 1)` expand and a 200 ms
//! `cubic-bezier(0.7, 0, 1, 0.5)` contract around the placement's tail pivot,
//! with no opacity fade. Reduced motion opens and closes instantly.

use std::rc::Rc;

use nsh_core::{
    TransformKind,
    element::{ElementRef, ImageSrc, element_ref, overlay, svg, watch_measure},
    prelude::*,
};

use super::CLEAR;
use super::button::{BUTTON_RADIUS, ButtonAppearance, button_padding, fluent_button_with};
use super::interaction::focus;
use super::menu_state::menu_state;
use crate::{
    icons::{IconStyle, icon_variant},
    material::{ACRYLIC_FALLBACK, acrylic_style, acrylic_texture, transparency_enabled},
    theme::FluentTheme,
};

#[cfg(test)]
mod tests;

/// Expand animation duration in milliseconds (WinUI default).
pub const EXPAND_MS: f32 = 300.0;
/// Contract animation duration in milliseconds (WinUI default).
pub const CONTRACT_MS: f32 = 200.0;
/// WinUI's expand curve: `cubic-bezier(0.1, 0.9, 0.2, 1.0)`.
pub const EXPAND_EASING: Easing = Easing::Bezier(0.1, 0.9, 0.2, 1.0);
/// WinUI's contract curve: `cubic-bezier(0.7, 0.0, 1.0, 0.5)`.
pub const CONTRACT_EASING: Easing = Easing::Bezier(0.7, 0.0, 1.0, 0.5);

const CONTENT_ELEVATION: f32 = 32.0;
const TAIL_LONG_SIDE_ACTUAL: f32 = 20.0;
const TAIL_SHORT_SIDE: f32 = 8.0;
const TAIL_MARGIN: f32 = 10.0;
const MINIMUM_TIP_EDGE_TO_TAIL_CENTER: f32 = 28.0;
const UNTARGETED_WINDOW_EDGE_MARGIN: f32 = 24.0;
const DEFAULT_TIP_SIZE: f32 = 320.0;

const CONTENT_MIN_WIDTH: f32 = 304.0;
const CONTENT_MAX_WIDTH: f32 = 320.0;
const CONTENT_MIN_HEIGHT: f32 = 24.0;
const CONTENT_MAX_HEIGHT: f32 = 504.0;
const CONTENT_PADDING: f32 = 12.0;
const TIP_RADIUS: f32 = 8.0;
const ALTERNATE_CLOSE_SIZE: f32 = 40.0;
const ALTERNATE_CLOSE_VISUAL: f32 = 32.0;
const ALTERNATE_CLOSE_GLYPH: f32 = 16.0;
const ALTERNATE_CLOSE_GROUP: &str = "fluent-teaching-tip-close";

const TERTIARY_BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xf9f9f9, 0x282828);

/// Runs `future` detached from the current reactive owner. Completion tasks
/// started from an effect must outlive that effect's next run (a measurement
/// settling after the first layout re-runs placement, and an effect-owned
/// task would be cancelled before it is polled); callers guard stale results
/// with the generation counter and the `alive` flag.
fn spawn_detached<F: Future<Output = ()> + 'static>(future: F) {
    Owner::detached().run(|| {
        drop(spawn(future));
    });
}

/// `TeachingTipPlacementMode`: where the tip tries to sit relative to its
/// target (or the window edge when untargeted).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TeachingTipPlacementMode {
    /// Choose automatically from the space around the target.
    #[default]
    Auto,
    Top,
    Bottom,
    Left,
    Right,
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
    Center,
}

/// `TeachingTipHeroContentPlacementMode`: which side of the tip the hero
/// content occupies.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TeachingTipHeroContentPlacementMode {
    /// Follow the effective placement: bottom for the bottom family, top
    /// otherwise.
    #[default]
    Auto,
    Top,
    Bottom,
}

/// `TeachingTipTailVisibility`: whether the tail points at the target.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TeachingTipTailVisibility {
    /// Show the tail only when targeted.
    #[default]
    Auto,
    /// Show the tail even when untargeted, at the effective placement.
    Visible,
    /// Never show the tail.
    Collapsed,
}

/// `TeachingTipCloseReason`: why a tip is closing or has closed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TeachingTipCloseReason {
    /// A close button (the footer button or the header X) was pressed.
    CloseButton,
    /// The light-dismiss surface or Escape dismissed the tip.
    LightDismiss,
    /// The open state changed or the tip did not fit.
    #[default]
    Programmatic,
}

/// `TeachingTip`'s properties. Content factories are called once when the tip
/// mounts; text and icon properties follow their [`Prop`]s.
#[derive(Clone)]
pub struct TeachingTipSettings {
    /// `Title`: the semibold heading. Empty hides it.
    pub title: Prop<Option<SharedString>>,
    /// `Subtitle`: the body line under the title. Empty hides it.
    pub subtitle: Prop<Option<SharedString>>,
    /// `IconSource`: a Fluent icon catalog name drawn at 20 DIP (for example
    /// `"arrow_sync"`). `None` hides the icon.
    pub icon: Prop<Option<SharedString>>,
    /// `Content`: arbitrary main content below the title row.
    pub content: Option<Rc<dyn Fn() -> AnyElement>>,
    /// `HeroContent`: edge-to-edge content at the top or bottom of the tip.
    pub hero_content: Option<Rc<dyn Fn() -> AnyElement>>,
    /// `ActionButtonContent`: the footer's left button. `None` hides it.
    pub action_button_content: Prop<Option<SharedString>>,
    /// `CloseButtonContent`: the footer's right close button. `None` hides it.
    pub close_button_content: Prop<Option<SharedString>>,
    /// `PreferredPlacement`.
    pub preferred_placement: Prop<TeachingTipPlacementMode>,
    /// `HeroContentPlacement`.
    pub hero_content_placement: Prop<TeachingTipHeroContentPlacementMode>,
    /// `TailVisibility`.
    pub tail_visibility: Prop<TeachingTipTailVisibility>,
    /// `PlacementMargin`, in WinUI's `Left, Top, Right, Bottom` edges.
    pub placement_margin: Prop<EdgeInsets>,
    /// `ShouldConstrainToRootBounds` (default `true`).
    pub should_constrain_to_root_bounds: Prop<bool>,
    /// `IsLightDismissEnabled` (default `false`). When enabled the tip uses
    /// the transient acrylic surface, shows a full-window dismiss shield and
    /// takes focus on open.
    pub is_light_dismiss_enabled: Prop<bool>,
    /// `Target`: the element the tail points at. `None` places the tip
    /// against the window edge.
    pub target: Option<ElementRef>,
}

impl Default for TeachingTipSettings {
    fn default() -> Self {
        Self {
            title: Prop::from(None),
            subtitle: Prop::from(None),
            icon: Prop::from(None),
            content: None,
            hero_content: None,
            action_button_content: Prop::from(None),
            close_button_content: Prop::from(None),
            preferred_placement: Prop::from(TeachingTipPlacementMode::Auto),
            hero_content_placement: Prop::from(TeachingTipHeroContentPlacementMode::Auto),
            tail_visibility: Prop::from(TeachingTipTailVisibility::Auto),
            placement_margin: Prop::from(EdgeInsets::all(px(0.0))),
            should_constrain_to_root_bounds: Prop::from(true),
            is_light_dismiss_enabled: Prop::from(false),
            target: None,
        }
    }
}

impl TeachingTipSettings {
    /// WinUI's defaults: empty text and content, `Auto` placement and tail,
    /// zero margin, constrained to the root, not light dismissible.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Title`.
    pub fn title(mut self, title: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.title = title.into();
        self
    }

    /// `Subtitle`.
    pub fn subtitle(mut self, subtitle: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// `IconSource`, as a Fluent icon catalog name.
    pub fn icon(mut self, icon: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.icon = icon.into();
        self
    }

    /// `Content`.
    pub fn content(mut self, content: impl Fn() -> AnyElement + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }

    /// `HeroContent`.
    pub fn hero_content(mut self, hero_content: impl Fn() -> AnyElement + 'static) -> Self {
        self.hero_content = Some(Rc::new(hero_content));
        self
    }

    /// `ActionButtonContent`.
    pub fn action_button_content(mut self, content: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.action_button_content = content.into();
        self
    }

    /// `CloseButtonContent`.
    pub fn close_button_content(mut self, content: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.close_button_content = content.into();
        self
    }

    /// `PreferredPlacement`.
    pub fn preferred_placement(
        mut self,
        placement: impl Into<Prop<TeachingTipPlacementMode>>,
    ) -> Self {
        self.preferred_placement = placement.into();
        self
    }

    /// `HeroContentPlacement`.
    pub fn hero_content_placement(
        mut self,
        placement: impl Into<Prop<TeachingTipHeroContentPlacementMode>>,
    ) -> Self {
        self.hero_content_placement = placement.into();
        self
    }

    /// `TailVisibility`.
    pub fn tail_visibility(
        mut self,
        visibility: impl Into<Prop<TeachingTipTailVisibility>>,
    ) -> Self {
        self.tail_visibility = visibility.into();
        self
    }

    /// `PlacementMargin`, in `Left, Top, Right, Bottom` order.
    pub fn placement_margin(mut self, margin: impl Into<Prop<EdgeInsets>>) -> Self {
        self.placement_margin = margin.into();
        self
    }

    /// `ShouldConstrainToRootBounds`.
    pub fn should_constrain_to_root_bounds(mut self, constrain: impl Into<Prop<bool>>) -> Self {
        self.should_constrain_to_root_bounds = constrain.into();
        self
    }

    /// `IsLightDismissEnabled`.
    pub fn is_light_dismiss_enabled(mut self, enabled: impl Into<Prop<bool>>) -> Self {
        self.is_light_dismiss_enabled = enabled.into();
        self
    }

    /// `Target`.
    pub fn target(mut self, target: &ElementRef) -> Self {
        self.target = Some(*target);
        self
    }
}

/// `TeachingTip`'s events. Every handler is optional.
#[derive(Clone, Default)]
pub struct TeachingTipEvents {
    /// `IsOpen` changed: request the new open state.
    pub on_open_change: Option<Rc<dyn Fn(bool)>>,
    /// `ActionButtonClick`: the action button was pressed. The tip stays
    /// open, as in WinUI.
    pub on_action_button_click: Option<Rc<dyn Fn()>>,
    /// `CloseButtonClick`: either close button was pressed, before the tip
    /// starts closing.
    pub on_close_button_click: Option<Rc<dyn Fn()>>,
    /// `Closing`: the tip is about to close. Return `true` to cancel the
    /// close (WinUI's `ClosingEventArgs.Cancel`).
    pub on_closing: Option<Rc<dyn Fn(TeachingTipCloseReason) -> bool>>,
    /// `Closed`: the close animation finished (or closed instantly under
    /// reduced motion) and the tip unmounted.
    pub on_closed: Option<Rc<dyn Fn(TeachingTipCloseReason)>>,
    /// `Opened` (preview): the expand animation finished.
    pub on_opened: Option<Rc<dyn Fn()>>,
}

impl TeachingTipEvents {
    /// No handlers.
    pub fn new() -> Self {
        Self::default()
    }

    /// `IsOpen` change request.
    pub fn on_open_change(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// `ActionButtonClick`.
    pub fn on_action_button_click(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_action_button_click = Some(Rc::new(handler));
        self
    }

    /// `CloseButtonClick`.
    pub fn on_close_button_click(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_close_button_click = Some(Rc::new(handler));
        self
    }

    /// `Closing`: return `true` to cancel the close.
    pub fn on_closing(
        mut self,
        handler: impl Fn(TeachingTipCloseReason) -> bool + 'static,
    ) -> Self {
        self.on_closing = Some(Rc::new(handler));
        self
    }

    /// `Closed`.
    pub fn on_closed(mut self, handler: impl Fn(TeachingTipCloseReason) + 'static) -> Self {
        self.on_closed = Some(Rc::new(handler));
        self
    }

    /// `Opened`.
    pub fn on_opened(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_opened = Some(Rc::new(handler));
        self
    }
}

/// A WinUI `TeachingTip` whose open state is kept internally.
pub fn fluent_teaching_tip(
    settings: TeachingTipSettings,
    events: TeachingTipEvents,
) -> impl IntoElement {
    fluent_teaching_tip_with_open(settings, None, false, events)
}

/// A WinUI `TeachingTip` with an optional controlled open state, mirroring
/// [`fluent_time_picker_with_open`](super::fluent_time_picker_with_open).
pub fn fluent_teaching_tip_with_open(
    settings: TeachingTipSettings,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    events: TeachingTipEvents,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette();
    let on_open_change = events
        .on_open_change
        .clone()
        .unwrap_or_else(|| Rc::new(|_| {}));
    let (is_open, change_open) =
        menu_state(open.into(), default_open, false.into(), on_open_change);

    let title = settings.title;
    let subtitle = settings.subtitle;
    let icon = settings.icon;
    let action_content = settings.action_button_content;
    let close_content = settings.close_button_content;
    let preferred = settings.preferred_placement;
    let hero_setting = settings.hero_content_placement;
    let tail_visibility = settings.tail_visibility;
    let margin = settings.placement_margin;
    let constrain = settings.should_constrain_to_root_bounds;
    let light_dismiss = settings.is_light_dismiss_enabled;
    let content_factory = settings.content.clone();
    let hero_factory = settings.hero_content.clone();
    let target_ref = settings.target;
    let has_hero = hero_factory.is_some();

    let on_action = events.on_action_button_click.clone();
    let on_close = events.on_close_button_click.clone();
    let on_closing = events.on_closing.clone();
    let on_closed = events.on_closed.clone();
    let on_opened = events.on_opened.clone();

    let last_reason = signal(TeachingTipCloseReason::Programmatic);

    let action_clicked: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(handler) = &on_action {
            handler();
        }
    });
    let close_clicked: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(handler) = &on_close {
            handler();
        }
        last_reason.set(TeachingTipCloseReason::CloseButton);
        change_open(false);
    });

    let tip_ref = element_ref();
    let hero_ref = element_ref();
    let nonhero_ref = element_ref();
    let action_ref = element_ref();
    let close_ref = element_ref();
    let alternate_ref = element_ref();
    let tip_rtl = tip_ref.layout_rtl();
    let target_rtl = target_ref.map(|target| target.layout_rtl());

    let mounted = signal(false);
    let closing = signal(false);
    let positioned = signal(false);
    let tip_size = signal(Size {
        width: Points(0.0),
        height: Points(0.0),
    });
    let root_size = signal(Size {
        width: Points(0.0),
        height: Points(0.0),
    });
    let target_bounds = signal(None::<TipRect>);
    let hero_height = signal(0.0_f32);
    let nonhero_height = signal(0.0_f32);
    let position = signal(Point {
        x: Points(0.0),
        y: Points(0.0),
    });
    let cached_placement = signal(TeachingTipPlacementMode::Auto);
    let tail_placement = signal(TeachingTipPlacementMode::Auto);
    let hero_placement = signal(TeachingTipHeroContentPlacementMode::Top);
    let measured_size = signal(Size {
        width: Points(0.0),
        height: Points(0.0),
    });
    let last_hero_setting = signal(TeachingTipHeroContentPlacementMode::Auto);
    let generation = signal(0_u64);
    let was_open = signal(false);
    // Set when the component's owner is disposed, so detached completion
    // tasks do not touch signals that went with it.
    let alive = Rc::new(std::cell::Cell::new(true));
    {
        let alive = Rc::clone(&alive);
        cleanup(move || alive.set(false));
    }

    let scale_x = animated_value(1.0_f32);
    let scale_y = animated_value(1.0_f32);

    watch_measure(
        move || tip_ref.node(),
        move |measurement: &Measurement, root: Size<Points>| {
            let size = measurement.frame.size;
            if size.width.0 > 0.0 && size.height.0 > 0.0 {
                tip_size.set(size);
            }
            root_size.set(root);
        },
    );
    if let Some(target) = target_ref {
        watch_measure(
            move || target.node(),
            move |measurement: &Measurement, root: Size<Points>| {
                target_bounds.set(Some(TipRect::new(
                    measurement.page.x.0,
                    measurement.page.y.0,
                    measurement.frame.size.width.0,
                    measurement.frame.size.height.0,
                )));
                root_size.set(root);
            },
        );
    }
    watch_measure(
        move || hero_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            let height = measurement.frame.size.height.0;
            if (hero_height.get_untracked() - height).abs() > 0.01 {
                hero_height.set(height);
            }
        },
    );
    watch_measure(
        move || nonhero_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            let height = measurement.frame.size.height.0;
            if (nonhero_height.get_untracked() - height).abs() > 0.01 {
                nonhero_height.set(height);
            }
        },
    );

    let finalize_on_closed = on_closed.clone();
    let finalize_close: Rc<dyn Fn(TeachingTipCloseReason)> = Rc::new(move |reason| {
        scale_x.stop();
        scale_y.stop();
        scale_x.set(1.0);
        scale_y.set(1.0);
        // A reopened tip must wait for fresh measurement so placement and
        // focus see the new subtree's elements.
        tip_size.set(Size {
            width: Points(0.0),
            height: Points(0.0),
        });
        hero_height.set(0.0);
        nonhero_height.set(0.0);
        mounted.set(false);
        closing.set(false);
        positioned.set(false);
        cached_placement.set(TeachingTipPlacementMode::Auto);
        tail_placement.set(TeachingTipPlacementMode::Auto);
        if let Some(handler) = &finalize_on_closed {
            handler(reason);
        }
    });

    // Open/close lifecycle: open mounts the tip and waits for measurement;
    // close raises the cancelable Closing event, plays the 200 ms contract
    // animation, then unmounts and raises Closed.
    {
        let finalize = Rc::clone(&finalize_close);
        let on_closing = on_closing.clone();
        let on_opened = on_opened.clone();
        let alive = Rc::clone(&alive);
        effect(move || {
            let open = is_open.get();
            let was = was_open.get_untracked();
            if open == was {
                return;
            }
            was_open.set(open);
            let reduced = untracked(|| theme.reduced_motion());
            if open {
                let was_closing = closing.get_untracked();
                last_reason.set(TeachingTipCloseReason::Programmatic);
                let id = generation.get_untracked().wrapping_add(1);
                generation.set(id);
                if was_closing {
                    // Reopened during the contract animation: continue from
                    // the live scale towards fully open.
                    closing.set(false);
                    scale_x.stop();
                    scale_y.stop();
                    if reduced {
                        scale_x.set(1.0);
                        scale_y.set(1.0);
                        if let Some(handler) = &on_opened {
                            handler();
                        }
                    } else {
                        let end_x = scale_x.timing(1.0, EXPAND_MS, EXPAND_EASING);
                        let end_y = scale_y.timing(1.0, EXPAND_MS, EXPAND_EASING);
                        let on_opened = on_opened.clone();
                        let alive = Rc::clone(&alive);
                        spawn_detached(async move {
                            let _ = end_x.await;
                            let _ = end_y.await;
                            if !alive.get() {
                                return;
                            }
                            if generation.get_untracked() == id
                                && is_open.get_untracked()
                                && !closing.get_untracked()
                                && positioned.get_untracked()
                                && let Some(handler) = &on_opened
                            {
                                handler();
                            }
                        });
                    }
                } else if !(mounted.get_untracked() && positioned.get_untracked()) {
                    mounted.set(true);
                    positioned.set(false);
                    cached_placement.set(TeachingTipPlacementMode::Auto);
                }
            } else {
                if !mounted.get_untracked() || !positioned.get_untracked() {
                    tip_size.set(Size {
                        width: Points(0.0),
                        height: Points(0.0),
                    });
                    hero_height.set(0.0);
                    nonhero_height.set(0.0);
                    mounted.set(false);
                    closing.set(false);
                    positioned.set(false);
                    return;
                }
                if closing.get_untracked() {
                    return;
                }
                let reason = last_reason.get_untracked();
                if let Some(handler) = &on_closing
                    && handler(reason)
                {
                    // Canceled: revert IsOpen to true. A controlled owner
                    // that keeps it closed drops the tip silently.
                    change_open(true);
                    if untracked(|| is_open.get()) {
                        was_open.set(true);
                    } else {
                        let id = generation.get_untracked().wrapping_add(1);
                        generation.set(id);
                        scale_x.stop();
                        scale_y.stop();
                        scale_x.set(1.0);
                        scale_y.set(1.0);
                        tip_size.set(Size {
                            width: Points(0.0),
                            height: Points(0.0),
                        });
                        hero_height.set(0.0);
                        nonhero_height.set(0.0);
                        mounted.set(false);
                        closing.set(false);
                        positioned.set(false);
                        cached_placement.set(TeachingTipPlacementMode::Auto);
                        tail_placement.set(TeachingTipPlacementMode::Auto);
                    }
                    return;
                }
                let id = generation.get_untracked().wrapping_add(1);
                generation.set(id);
                scale_x.stop();
                scale_y.stop();
                if reduced {
                    finalize(reason);
                } else {
                    closing.set(true);
                    let size = tip_size.get_untracked();
                    let (end_scale_x, end_scale_y) =
                        contract_end_scale(size.width.0, size.height.0);
                    let end_x = scale_x.timing(end_scale_x, CONTRACT_MS, CONTRACT_EASING);
                    let end_y = scale_y.timing(end_scale_y, CONTRACT_MS, CONTRACT_EASING);
                    let finalize = Rc::clone(&finalize);
                    let alive = Rc::clone(&alive);
                    spawn_detached(async move {
                        let _ = end_x.await;
                        let _ = end_y.await;
                        if !alive.get() {
                            return;
                        }
                        if generation.get_untracked() == id
                            && closing.get_untracked()
                            && !is_open.get_untracked()
                        {
                            finalize(reason);
                        }
                    });
                }
            }
        });
    }

    // Placement, tail, hero side and position follow the measured tip, target,
    // root and settings. The first successful placement starts the expand.
    {
        let on_opened = on_opened.clone();
        let alive = Rc::clone(&alive);
        effect(move || {
            if !is_open.get() || !mounted.get() {
                return;
            }
            let size = tip_size.get();
            let root = root_size.get();
            if size.width.0 <= 0.0
                || size.height.0 <= 0.0
                || root.width.0 <= 0.0
                || root.height.0 <= 0.0
            {
                return;
            }
            let preferred_placement = preferred.get();
            let margins = Margins::from_edges(margin.get());
            let constrain_to_root = constrain.get();
            let tail_visibility_mode = tail_visibility.get();
            let hero_content_placement = hero_setting.get();

            if measured_size.get_untracked() != size {
                measured_size.set(size);
                cached_placement.set(TeachingTipPlacementMode::Auto);
            }
            if last_hero_setting.get_untracked() != hero_content_placement {
                last_hero_setting.set(hero_content_placement);
                cached_placement.set(TeachingTipPlacementMode::Auto);
            }

            let target_rtl_value = target_rtl.as_ref().and_then(|signal| signal.get());
            let target_bounds_value = target_bounds.get();
            if target_ref.is_some() && (target_rtl_value.is_none() || target_bounds_value.is_none())
            {
                // Wait for the target to be laid out so a targeted tip does
                // not flash as untargeted first.
                return;
            }
            let target_present = target_ref.is_some() && target_bounds_value.is_some();
            let rtl = tip_rtl.get().or(target_rtl_value).unwrap_or(false);
            let target_rect = target_bounds_value.unwrap_or_default();

            let input = PlacementInput {
                content_width: size.width.0,
                content_height: size.height.0,
                target: target_present.then_some(target_rect),
                window_width: root.width.0,
                window_height: root.height.0,
                preferred: preferred_placement,
                constrain: constrain_to_root,
                rtl,
                cached: cached_placement.get_untracked(),
                hero_present: has_hero,
                hero_setting: hero_content_placement,
                hero_height: hero_height.get(),
                non_hero_height: nonhero_height.get(),
            };
            let (placement, does_not_fit) = determine_effective_placement(&input);
            if does_not_fit {
                if positioned.get_untracked() {
                    change_open(false);
                } else {
                    // Does not fit before opening: WinUI raises Closing
                    // without a deferral (cancel is ignored), then Closed,
                    // then IsOpen(false).
                    let reason = last_reason.get_untracked();
                    if let Some(handler) = &on_closing {
                        let _ = handler(reason);
                    }
                    if let Some(handler) = &on_closed {
                        handler(reason);
                    }
                    scale_x.stop();
                    scale_y.stop();
                    scale_x.set(1.0);
                    scale_y.set(1.0);
                    tip_size.set(Size {
                        width: Points(0.0),
                        height: Points(0.0),
                    });
                    hero_height.set(0.0);
                    nonhero_height.set(0.0);
                    mounted.set(false);
                    closing.set(false);
                    positioned.set(false);
                    cached_placement.set(TeachingTipPlacementMode::Auto);
                    tail_placement.set(TeachingTipPlacementMode::Auto);
                    change_open(false);
                    if untracked(|| is_open.get()) {
                        was_open.set(false);
                    }
                }
                return;
            }
            if cached_placement.get_untracked() != placement {
                cached_placement.set(placement);
            }
            let tail = effective_tail_placement(placement, target_present, tail_visibility_mode);
            tail_placement.set(tail);
            hero_placement.set(effective_hero_placement(tail, hero_content_placement));

            let (x, y) = if target_present {
                position_targeted(placement, target_rect, size.width.0, size.height.0, margins)
            } else {
                position_untargeted(
                    flow_adjusted(preferred_placement, rtl),
                    root.width.0,
                    root.height.0,
                    size.width.0,
                    size.height.0,
                    margins,
                )
            };
            position.set(Point {
                x: Points(x),
                y: Points(y),
            });

            if !positioned.get_untracked() {
                positioned.set(true);
                let id = generation.get_untracked();
                let reduced = untracked(|| theme.reduced_motion());
                if light_dismiss.get() {
                    // WinUI focuses the first focusable element in the tip
                    // when a light-dismiss tip opens.
                    if action_content.get().is_some() {
                        action_ref.focus();
                    } else if close_content.get().is_some() {
                        close_ref.focus();
                    }
                }
                scale_x.stop();
                scale_y.stop();
                if reduced {
                    scale_x.set(1.0);
                    scale_y.set(1.0);
                    if let Some(handler) = &on_opened {
                        handler();
                    }
                } else {
                    let (start_x, start_y) = expand_start_scale(size.width.0, size.height.0);
                    scale_x.set(start_x);
                    scale_y.set(start_y);
                    let end_x = scale_x.timing(1.0, EXPAND_MS, EXPAND_EASING);
                    let end_y = scale_y.timing(1.0, EXPAND_MS, EXPAND_EASING);
                    let on_opened = on_opened.clone();
                    let alive = Rc::clone(&alive);
                    spawn_detached(async move {
                        let _ = end_x.await;
                        let _ = end_y.await;
                        if !alive.get() {
                            return;
                        }
                        if generation.get_untracked() == id
                            && is_open.get_untracked()
                            && !closing.get_untracked()
                            && positioned.get_untracked()
                            && let Some(handler) = &on_opened
                        {
                            handler();
                        }
                    });
                }
            }
        });
    }

    // Turning reduced motion on while open or closing snaps to the end state.
    {
        let finalize = Rc::clone(&finalize_close);
        effect(move || {
            if !theme.reduced_motion() {
                return;
            }
            let id = generation.get_untracked().wrapping_add(1);
            generation.set(id);
            scale_x.stop();
            scale_y.stop();
            if !mounted.get_untracked() {
                return;
            }
            if closing.get_untracked() && !is_open.get_untracked() {
                let reason = last_reason.get_untracked();
                finalize(reason);
            } else if is_open.get_untracked() {
                closing.set(false);
                scale_x.set(1.0);
                scale_y.set(1.0);
            }
        });
    }

    let acrylic_enabled = !p.high_contrast && transparency_enabled();
    let acrylic = move || acrylic_enabled && light_dismiss.get();

    let pivot = move || {
        let size = tip_size.get();
        pivot_for(tail_placement.get(), size.width.0, size.height.0)
    };
    // Until the first measurement, give the wrapper the maximum tip size so
    // the absolutely positioned tip can shrink-to-fit its natural content.
    let layout_width = move || {
        let width = tip_size.get().width.0;
        if width > 0.0 {
            width
        } else {
            CONTENT_MAX_WIDTH + 2.0 * TAIL_SHORT_SIDE
        }
    };
    let layout_height = move || {
        let height = tip_size.get().height.0;
        if height > 0.0 {
            height
        } else {
            CONTENT_MAX_HEIGHT + 2.0 * TAIL_SHORT_SIDE
        }
    };

    let tip_background = move || {
        if p.high_contrast {
            p.canvas
        } else if light_dismiss.get() {
            if acrylic_enabled {
                CLEAR
            } else {
                ACRYLIC_FALLBACK
            }
        } else {
            TERTIARY_BACKGROUND
        }
    };
    let tail_background = move || {
        if p.high_contrast {
            p.canvas
        } else if light_dismiss.get() {
            ACRYLIC_FALLBACK
        } else {
            TERTIARY_BACKGROUND
        }
    };

    let has_action = move || action_content.get().is_some();
    let has_close = move || close_content.get().is_some();
    let header_close = move || !has_close() && !light_dismiss.get();

    let dismiss_glyph = icon_variant(
        "dismiss",
        ALTERNATE_CLOSE_GLYPH as u16,
        IconStyle::Regular,
        None,
    )
    .expect("bundled dismiss glyph")
    .svg_markup()
    .expect("valid dismiss glyph SVG");
    let dismiss_src = ImageSrc::svg_markup(&dismiss_glyph);

    let alternate_colors = {
        let (
            rest_bg,
            rest_border,
            rest_fg,
            hover_bg,
            hover_border,
            hover_fg,
            pressed_bg,
            pressed_border,
            pressed_fg,
        ) = if p.high_contrast {
            (
                p.control_fill,
                p.control_fill,
                p.ink,
                p.action_text,
                p.action,
                p.action,
                p.action_text,
                p.action,
                p.action,
            )
        } else {
            (
                CLEAR,
                CLEAR,
                p.ink,
                p.subtle_fill_hover,
                p.subtle_fill_hover,
                p.ink,
                p.subtle_fill_pressed,
                p.subtle_fill_pressed,
                p.muted,
            )
        };
        (
            rest_bg,
            rest_border,
            rest_fg,
            hover_bg,
            hover_border,
            hover_fg,
            pressed_bg,
            pressed_border,
            pressed_fg,
        )
    };
    let (
        close_rest_bg,
        close_rest_border,
        close_rest_fg,
        close_hover_bg,
        close_hover_border,
        close_hover_fg,
        close_pressed_bg,
        close_pressed_border,
        close_pressed_fg,
    ) = alternate_colors;

    let build_tip = move || {
        let mut content_root = view()
            .relative()
            .flex_col()
            .min_w(px(CONTENT_MIN_WIDTH))
            .max_w(px(CONTENT_MAX_WIDTH))
            .min_h(px(CONTENT_MIN_HEIGHT))
            .max_h(px(CONTENT_MAX_HEIGHT))
            .rounded(px(TIP_RADIUS))
            .overflow_hidden()
            .border(px(1.0))
            .border_color(p.surface_edge())
            .bg(tip_background)
            .style_with(move |style| {
                let style = if acrylic() {
                    acrylic_style(style)
                } else {
                    style
                };
                p.theme_shadow(style, CONTENT_ELEVATION)
            })
            .role(AccessibilityRole::Group)
            .label(move || title.get().unwrap_or_default());

        if acrylic_enabled {
            content_root = content_root.child(when(acrylic, || {
                view()
                    .absolute()
                    .inset_0()
                    .pointer_events(PointerEvents::None)
                    .accessibility_elements_hidden(true)
                    .child(
                        image(acrylic_texture())
                            .size_full()
                            .object_fit(ResizeMode::Stretch),
                    )
            }));
        }

        let hero_top = {
            let hero_factory = hero_factory.clone();
            when(
                move || {
                    has_hero && hero_placement.get() == TeachingTipHeroContentPlacementMode::Top
                },
                move || {
                    let hero_factory = hero_factory.clone();
                    view()
                        .w_full()
                        .flex_shrink(0.0)
                        .element_ref(&hero_ref)
                        .child((hero_factory.expect("hero content present"))())
                },
            )
        };
        let hero_bottom = {
            let hero_factory = hero_factory.clone();
            when(
                move || {
                    has_hero && hero_placement.get() == TeachingTipHeroContentPlacementMode::Bottom
                },
                move || {
                    let hero_factory = hero_factory.clone();
                    view()
                        .w_full()
                        .flex_shrink(0.0)
                        .element_ref(&hero_ref)
                        .child((hero_factory.expect("hero content present"))())
                },
            )
        };

        let title_row = when(
            move || {
                icon.get().as_deref().and_then(icon_markup).is_some()
                    || title.get().as_deref().is_some_and(|s| !s.is_empty())
                    || subtitle.get().as_deref().is_some_and(|s| !s.is_empty())
            },
            move || {
                let icon_view = when(
                    move || icon.get().as_deref().and_then(icon_markup).is_some(),
                    move || {
                        view()
                            .flex_none()
                            .mr(px(CONTENT_PADDING))
                            .w(px(20.0))
                            .h(px(20.0))
                            .child(
                                svg(move || {
                                    let markup = icon
                                        .get()
                                        .as_deref()
                                        .and_then(icon_markup)
                                        .unwrap_or_default();
                                    ImageSrc::svg_markup(&markup)
                                })
                                .size(px(20.0))
                                .text_color(p.ink)
                                .accessibility_elements_hidden(true),
                            )
                    },
                );
                let title_view = when(
                    move || title.get().as_deref().is_some_and(|s| !s.is_empty()),
                    move || {
                        text(move || title.get().unwrap_or_default())
                            .w_full()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(14.0))
                            .line_height(px(20.0))
                            .text_color(p.ink)
                            .whitespace_normal()
                    },
                );
                let subtitle_view = when(
                    move || subtitle.get().as_deref().is_some_and(|s| !s.is_empty()),
                    move || {
                        text(move || subtitle.get().unwrap_or_default())
                            .w_full()
                            .font_weight(FontWeight::NORMAL)
                            .text_size(px(14.0))
                            .line_height(px(20.0))
                            .text_color(p.ink)
                            .whitespace_normal()
                    },
                );
                view()
                    .flex_row()
                    .items_center()
                    .w_full()
                    .child(icon_view)
                    .child(
                        view()
                            .flex_col()
                            .flex_1()
                            .min_w(px(0.0))
                            .mr(move || {
                                let header_close =
                                    close_content.get().is_none() && !light_dismiss.get();
                                px(if header_close { 28.0 } else { 0.0 })
                            })
                            .child(title_view)
                            .child(subtitle_view),
                    )
            },
        );

        let main_content = {
            let content_present = content_factory.clone();
            let content_factory = content_factory.clone();
            when(
                move || content_present.is_some(),
                move || {
                    let content_factory = content_factory.clone();
                    view()
                        .w_full()
                        .mt(px(CONTENT_PADDING))
                        .child((content_factory.expect("content present"))())
                },
            )
        };

        let row_action_clicked = Rc::clone(&action_clicked);
        let row_close_clicked = Rc::clone(&close_clicked);
        let button_row = when(
            move || has_action() || has_close(),
            move || {
                let action_clicked = Rc::clone(&row_action_clicked);
                let close_clicked = Rc::clone(&row_close_clicked);
                let action_button = when(has_action, move || {
                    let label = action_content;
                    let action_clicked = Rc::clone(&action_clicked);
                    button_padding(fluent_button_with(
                        Prop::bind(move || label.get()),
                        ButtonAppearance::Default,
                        false,
                        move || action_clicked(),
                        text(move || label.get().unwrap_or_default())
                            .font_weight(FontWeight::NORMAL)
                            .text_size(px(14.0))
                            .line_height(px(20.0))
                            .whitespace_normal()
                            .accessibility_elements_hidden(true),
                    ))
                    .flex_1()
                    .min_w(px(0.0))
                    .element_ref(&action_ref)
                });
                let close_button = when(has_close, move || {
                    let label = close_content;
                    let close_clicked = Rc::clone(&close_clicked);
                    button_padding(fluent_button_with(
                        Prop::bind(move || label.get()),
                        ButtonAppearance::Default,
                        false,
                        move || close_clicked(),
                        text(move || label.get().unwrap_or_default())
                            .font_weight(FontWeight::NORMAL)
                            .text_size(px(14.0))
                            .line_height(px(20.0))
                            .whitespace_normal()
                            .accessibility_elements_hidden(true),
                    ))
                    .flex_1()
                    .min_w(px(0.0))
                    .element_ref(&close_ref)
                });
                view()
                    .flex_row()
                    .w_full()
                    .gap(px(8.0))
                    .pt(px(CONTENT_PADDING))
                    .child(action_button)
                    .child(close_button)
            },
        );

        let alternate_close = {
            let close_clicked = Rc::clone(&close_clicked);
            let close_dismiss_src = dismiss_src.clone();
            when(header_close, move || {
                let close_clicked = Rc::clone(&close_clicked);
                let close_dismiss_src = close_dismiss_src.clone();
                nsh_base::button()
                    .accessibility_label("Close")
                    .element_ref(&alternate_ref)
                    .group_named(ALTERNATE_CLOSE_GROUP)
                    .absolute()
                    .top(px(0.0))
                    .right(px(0.0))
                    .size(px(ALTERNATE_CLOSE_SIZE))
                    .items_center()
                    .justify_center()
                    .on_press(move || close_clicked())
                    .child(
                        view()
                            .size(px(ALTERNATE_CLOSE_VISUAL))
                            .rounded(px(BUTTON_RADIUS))
                            .border(px(1.0))
                            .border_color(close_rest_border)
                            .bg(close_rest_bg)
                            .text_color(close_rest_fg)
                            .items_center()
                            .justify_center()
                            .group_hover_named(ALTERNATE_CLOSE_GROUP, move |style| {
                                style
                                    .bg(close_hover_bg)
                                    .border_color(close_hover_border)
                                    .text_color(close_hover_fg)
                            })
                            .group_active_named(ALTERNATE_CLOSE_GROUP, move |style| {
                                style
                                    .bg(close_pressed_bg)
                                    .border_color(close_pressed_border)
                                    .text_color(close_pressed_fg)
                            })
                            .group_focus_visible_named(ALTERNATE_CLOSE_GROUP, move |style| {
                                focus(style, p)
                            })
                            .pointer_events(PointerEvents::None)
                            .child(
                                svg(close_dismiss_src.clone())
                                    .size(px(ALTERNATE_CLOSE_GLYPH))
                                    .text_color(close_rest_fg)
                                    .group_hover_named(ALTERNATE_CLOSE_GROUP, move |style| {
                                        style.text_color(close_hover_fg)
                                    })
                                    .group_active_named(ALTERNATE_CLOSE_GROUP, move |style| {
                                        style.text_color(close_pressed_fg)
                                    })
                                    .pointer_events(PointerEvents::None)
                                    .accessibility_elements_hidden(true),
                            ),
                    )
            })
        };

        let stack = view()
            .flex_col()
            .w_full()
            .p(px(CONTENT_PADDING))
            .child(title_row)
            .child(main_content)
            .child(button_row);

        let nonhero = view()
            .relative()
            .flex_col()
            .flex_shrink(1.0)
            .min_h(px(0.0))
            .w_full()
            .element_ref(&nonhero_ref)
            .child(
                scroll()
                    .w_full()
                    .min_h(px(0.0))
                    .max_h(move || {
                        let hero = if has_hero { hero_height.get() } else { 0.0 };
                        px((CONTENT_MAX_HEIGHT - hero).max(0.0))
                    })
                    .child(stack),
            )
            .child(alternate_close);

        content_root = content_root
            .child(hero_top)
            .child(nonhero)
            .child(hero_bottom);

        let tail = when(
            move || tail_placement.get() != TeachingTipPlacementMode::Auto,
            move || {
                svg(move || {
                    let mode = tail_placement.get();
                    let fill = color(tail_background());
                    let stroke = color(p.surface_edge());
                    ImageSrc::svg_markup(&tail_markup(mode, fill, stroke))
                })
                .absolute()
                .left(move || {
                    px(tail_box(tail_placement.get(), tip_size.get()).map_or(0.0, |b| b.x))
                })
                .top(
                    move || px(tail_box(tail_placement.get(), tip_size.get()).map_or(0.0, |b| b.y)),
                )
                .w(move || {
                    px(tail_box(tail_placement.get(), tip_size.get()).map_or(0.0, |b| b.width))
                })
                .h(move || {
                    px(tail_box(tail_placement.get(), tip_size.get()).map_or(0.0, |b| b.height))
                })
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
            },
        );

        view()
            .absolute()
            .left(move || px(-pivot().0))
            .top(move || px(-pivot().1))
            .relative()
            .flex_col()
            .p(px(TAIL_SHORT_SIDE))
            .element_ref(&tip_ref)
            .pointer_events(move || {
                if closing.get() {
                    PointerEvents::None
                } else {
                    PointerEvents::Auto
                }
            })
            .child(content_root)
            .child(tail)
    };

    let overlay_el = when(
        move || mounted.get(),
        move || {
            let build_tip = &build_tip;
            overlay()
                .inset_0()
                .closing(closing)
                .pointer_events(PointerEvents::BoxNone)
                .on_cancel(move || {
                    if is_open.get_untracked()
                        && !closing.get_untracked()
                        && light_dismiss.get_untracked()
                    {
                        last_reason.set(TeachingTipCloseReason::LightDismiss);
                        change_open(false);
                    }
                })
                .child(when(
                    move || light_dismiss.get() && positioned.get() && mounted.get(),
                    move || {
                        view()
                            .absolute()
                            .inset_0()
                            .pointer_events(PointerEvents::Auto)
                            .accessibility_elements_hidden(true)
                            .on_press(move || {
                                if is_open.get_untracked() && !closing.get_untracked() {
                                    last_reason.set(TeachingTipCloseReason::LightDismiss);
                                    change_open(false);
                                }
                            })
                    },
                ))
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .pointer_events(PointerEvents::BoxNone)
                        .child(
                            view()
                                .absolute()
                                .left(move || px(position.get().x.0))
                                .top(move || px(position.get().y.0))
                                .w(move || px(layout_width()))
                                .h(move || px(layout_height()))
                                .opacity(move || if positioned.get() { 1.0_f32 } else { 0.0_f32 })
                                .pointer_events(PointerEvents::BoxNone)
                                .child(
                                    view()
                                        .absolute()
                                        .left(move || px(pivot().0))
                                        .top(move || px(pivot().1))
                                        .w(move || px(layout_width()))
                                        .h(move || px(layout_height()))
                                        .origin_top_left()
                                        .bind_transform(TransformKind::ScaleX, &scale_x)
                                        .bind_transform(TransformKind::ScaleY, &scale_y)
                                        .pointer_events(PointerEvents::BoxNone)
                                        .child(build_tip()),
                                ),
                        ),
                )
        },
    );

    view().child(overlay_el)
}

fn icon_markup(name: &str) -> Option<String> {
    icon_variant(name, 20, IconStyle::Regular, None).and_then(|variant| variant.svg_markup().ok())
}

// --- Placement -----------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct TipRect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl TipRect {
    const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn right(self) -> f32 {
        self.x + self.width
    }

    fn bottom(self) -> f32 {
        self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Margins {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Margins {
    fn from_edges(edges: EdgeInsets) -> Self {
        Self {
            left: edges.left.0,
            top: edges.top.0,
            right: edges.right.0,
            bottom: edges.bottom.0,
        }
    }
}

struct PlacementInput {
    content_width: f32,
    content_height: f32,
    target: Option<TipRect>,
    window_width: f32,
    window_height: f32,
    preferred: TeachingTipPlacementMode,
    constrain: bool,
    rtl: bool,
    cached: TeachingTipPlacementMode,
    hero_present: bool,
    hero_setting: TeachingTipHeroContentPlacementMode,
    hero_height: f32,
    non_hero_height: f32,
}

fn flow_adjusted(placement: TeachingTipPlacementMode, rtl: bool) -> TeachingTipPlacementMode {
    use TeachingTipPlacementMode::*;
    if !rtl {
        return placement;
    }
    match placement {
        Auto => Auto,
        Left => Right,
        Right => Left,
        Top => Top,
        Bottom => Bottom,
        LeftBottom => RightBottom,
        LeftTop => RightTop,
        TopLeft => TopRight,
        TopRight => TopLeft,
        RightTop => LeftTop,
        RightBottom => LeftBottom,
        BottomRight => BottomLeft,
        BottomLeft => BottomRight,
        Center => Center,
    }
}

fn is_placement_bottom(placement: TeachingTipPlacementMode) -> bool {
    use TeachingTipPlacementMode::*;
    matches!(placement, Bottom | BottomLeft | BottomRight)
}

fn is_placement_left(placement: TeachingTipPlacementMode) -> bool {
    use TeachingTipPlacementMode::*;
    matches!(placement, Left | LeftTop | LeftBottom)
}

fn is_placement_right(placement: TeachingTipPlacementMode) -> bool {
    use TeachingTipPlacementMode::*;
    matches!(placement, Right | RightTop | RightBottom)
}

fn placement_fallback_order(preferred: TeachingTipPlacementMode) -> [TeachingTipPlacementMode; 13] {
    use TeachingTipPlacementMode::*;
    let mut order = [
        Top,
        Bottom,
        Left,
        Right,
        TopLeft,
        TopRight,
        BottomLeft,
        BottomRight,
        LeftTop,
        LeftBottom,
        RightTop,
        RightBottom,
        Center,
    ];
    if is_placement_bottom(preferred) {
        order.swap(0, 1);
        order.swap(4, 6);
        order.swap(5, 7);
    } else if is_placement_left(preferred) {
        order.swap(0, 2);
        order.swap(1, 3);
        order.swap(4, 8);
        order.swap(5, 9);
        order.swap(6, 10);
        order.swap(7, 11);
    } else if is_placement_right(preferred) {
        order.swap(0, 2);
        order.swap(1, 3);
        order.swap(4, 8);
        order.swap(5, 9);
        order.swap(6, 10);
        order.swap(7, 11);
        order.swap(0, 1);
        order.swap(4, 6);
        order.swap(5, 7);
    }
    if let Some(index) = order.iter().position(|mode| *mode == preferred) {
        order.rotate_left(index);
    }
    order
}

fn determine_effective_placement(input: &PlacementInput) -> (TeachingTipPlacementMode, bool) {
    use TeachingTipPlacementMode::*;
    if !input.constrain {
        let placement = flow_adjusted(input.preferred, input.rtl);
        if placement == Auto {
            return (Top, false);
        }
        return (placement, false);
    }
    if let Some(target) = input.target {
        determine_effective_placement_targeted(input, target)
    } else if input.window_height > input.content_height && input.window_width > input.content_width
    {
        (Bottom, false)
    } else {
        (Top, true)
    }
}

fn determine_effective_placement_targeted(
    input: &PlacementInput,
    target: TipRect,
) -> (TeachingTipPlacementMode, bool) {
    use TeachingTipPlacementMode::*;
    let mut available = [true; 14];
    available[Auto as usize] = false;

    let tip_height = input.content_height + TAIL_SHORT_SIDE;
    let tip_width = input.content_width + TAIL_SHORT_SIDE;

    if input.hero_present {
        if input.hero_height > input.non_hero_height - TAIL_LONG_SIDE_ACTUAL {
            available[Left as usize] = false;
            available[Right as usize] = false;
        }
        match input.hero_setting {
            TeachingTipHeroContentPlacementMode::Bottom => {
                for mode in [Top, TopRight, TopLeft, RightTop, LeftTop, Center] {
                    available[mode as usize] = false;
                }
            }
            TeachingTipHeroContentPlacementMode::Top => {
                for mode in [Bottom, BottomLeft, BottomRight, RightBottom, LeftBottom] {
                    available[mode as usize] = false;
                }
            }
            TeachingTipHeroContentPlacementMode::Auto => {}
        }
    }

    // Constrained to the root bounds, clipped and available bounds are the
    // window space around the target.
    let left = target.x;
    let top = target.y;
    let right = input.window_width - target.right();
    let bottom = input.window_height - target.bottom();

    if left < 0.0 {
        for mode in [LeftBottom, Left, LeftTop] {
            available[mode as usize] = false;
        }
    }
    if right < 0.0 {
        for mode in [RightBottom, Right, RightTop] {
            available[mode as usize] = false;
        }
    }
    if top < 0.0 {
        for mode in [TopLeft, Top, TopRight] {
            available[mode as usize] = false;
        }
    }
    if bottom < 0.0 {
        for mode in [BottomLeft, Bottom, BottomRight] {
            available[mode as usize] = false;
        }
    }

    if left < -target.width / 2.0 || right < -target.width / 2.0 {
        for mode in [
            TopLeft,
            Top,
            TopRight,
            BottomLeft,
            Bottom,
            BottomRight,
            Center,
        ] {
            available[mode as usize] = false;
        }
    }
    if top < -target.height / 2.0 || bottom < -target.height / 2.0 {
        for mode in [
            LeftBottom,
            Left,
            LeftTop,
            RightBottom,
            Right,
            RightTop,
            Center,
        ] {
            available[mode as usize] = false;
        }
    }

    if tip_height > top {
        for mode in [Top, TopRight, TopLeft] {
            available[mode as usize] = false;
        }
    }
    if tip_height > top + target.height / 2.0 {
        available[Center as usize] = false;
    }
    if input.content_height - MINIMUM_TIP_EDGE_TO_TAIL_CENTER > top + target.height / 2.0 {
        for mode in [RightTop, LeftTop] {
            available[mode as usize] = false;
        }
    }
    if input.content_height / 2.0 > top + target.height / 2.0
        || input.content_height / 2.0 > bottom + target.height / 2.0
    {
        for mode in [Right, Left] {
            available[mode as usize] = false;
        }
    }
    if input.content_height - MINIMUM_TIP_EDGE_TO_TAIL_CENTER > bottom + target.height / 2.0 {
        for mode in [RightBottom, LeftBottom] {
            available[mode as usize] = false;
        }
    }
    if tip_height > bottom {
        for mode in [Bottom, BottomLeft, BottomRight] {
            available[mode as usize] = false;
        }
    }

    if tip_width > left {
        for mode in [Left, LeftTop, LeftBottom] {
            available[mode as usize] = false;
        }
    }
    if input.content_width - MINIMUM_TIP_EDGE_TO_TAIL_CENTER > left + target.width / 2.0 {
        for mode in [TopLeft, BottomLeft] {
            available[mode as usize] = false;
        }
    }
    if input.content_width / 2.0 > left + target.width / 2.0
        || input.content_width / 2.0 > right + target.width / 2.0
    {
        for mode in [Top, Bottom, Center] {
            available[mode as usize] = false;
        }
    }
    if input.content_width - MINIMUM_TIP_EDGE_TO_TAIL_CENTER > right + target.width / 2.0 {
        for mode in [TopRight, BottomRight] {
            available[mode as usize] = false;
        }
    }
    if tip_width > right {
        for mode in [Right, RightTop, RightBottom] {
            available[mode as usize] = false;
        }
    }

    // Keep the placement chosen earlier only while it is still available;
    // resizing the window or moving the target can invalidate it, in which
    // case rerun the fallback order below.
    if input.cached != Auto && available[input.cached as usize] {
        return (input.cached, false);
    }
    let wanted = flow_adjusted(input.preferred, input.rtl);
    let priorities = placement_fallback_order(wanted);
    for mode in priorities {
        if available[mode as usize] {
            return (mode, false);
        }
    }
    (Top, true)
}

fn position_targeted(
    placement: TeachingTipPlacementMode,
    target: TipRect,
    tip_width: f32,
    tip_height: f32,
    margins: Margins,
) -> (f32, f32) {
    use TeachingTipPlacementMode::*;
    let center_x = (2.0 * target.x + target.width - tip_width) / 2.0;
    let center_y = (2.0 * target.y + target.height - tip_height) / 2.0;
    let target_center_x = (2.0 * target.x + target.width) / 2.0;
    let target_center_y = (2.0 * target.y + target.height) / 2.0;
    match placement {
        Top | Auto => (center_x, target.y - tip_height - margins.top),
        Bottom => (center_x, target.y + target.height + margins.bottom),
        Left => (target.x - tip_width - margins.left, center_y),
        Right => (target.x + target.width + margins.right, center_y),
        TopRight => (
            target_center_x - MINIMUM_TIP_EDGE_TO_TAIL_CENTER,
            target.y - tip_height - margins.top,
        ),
        TopLeft => (
            target_center_x - tip_width + MINIMUM_TIP_EDGE_TO_TAIL_CENTER,
            target.y - tip_height - margins.top,
        ),
        BottomRight => (
            target_center_x - MINIMUM_TIP_EDGE_TO_TAIL_CENTER,
            target.y + target.height + margins.bottom,
        ),
        BottomLeft => (
            target_center_x - tip_width + MINIMUM_TIP_EDGE_TO_TAIL_CENTER,
            target.y + target.height + margins.bottom,
        ),
        LeftTop => (
            target.x - tip_width - margins.left,
            target_center_y - tip_height + MINIMUM_TIP_EDGE_TO_TAIL_CENTER,
        ),
        LeftBottom => (
            target.x - tip_width - margins.left,
            target_center_y - MINIMUM_TIP_EDGE_TO_TAIL_CENTER,
        ),
        RightTop => (
            target.x + target.width + margins.right,
            target_center_y - tip_height + MINIMUM_TIP_EDGE_TO_TAIL_CENTER,
        ),
        RightBottom => (
            target.x + target.width + margins.right,
            target_center_y - MINIMUM_TIP_EDGE_TO_TAIL_CENTER,
        ),
        Center => (
            center_x,
            target.y + target.height / 2.0 - tip_height - margins.top,
        ),
    }
}

fn position_untargeted(
    preferred: TeachingTipPlacementMode,
    window_width: f32,
    window_height: f32,
    tip_width: f32,
    tip_height: f32,
    margins: Margins,
) -> (f32, f32) {
    use TeachingTipPlacementMode::*;
    let far = |coordinate: f32, tip: f32, offset: f32| {
        coordinate - (tip + UNTARGETED_WINDOW_EDGE_MARGIN + offset)
    };
    let center = |near: f32, far_edge: f32, tip: f32, near_offset: f32, far_offset: f32| {
        (near + far_edge) / 2.0 - tip / 2.0 + near_offset - far_offset
    };
    let near = |coordinate: f32, offset: f32| UNTARGETED_WINDOW_EDGE_MARGIN + coordinate + offset;
    let center_x = center(0.0, window_width, tip_width, margins.left, margins.right);
    let center_y = center(0.0, window_height, tip_height, margins.top, margins.bottom);
    match preferred {
        Auto | Bottom => (center_x, far(window_height, tip_height, margins.bottom)),
        Top => (center_x, near(0.0, margins.top)),
        Left => (near(0.0, margins.left), center_y),
        Right => (far(window_width, tip_width, margins.right), center_y),
        TopRight => (
            far(window_width, tip_width, margins.right),
            near(0.0, margins.top),
        ),
        TopLeft => (near(0.0, margins.left), near(0.0, margins.top)),
        BottomRight => (
            far(window_width, tip_width, margins.right),
            far(window_height, tip_height, margins.bottom),
        ),
        BottomLeft => (
            near(0.0, margins.left),
            far(window_height, tip_height, margins.bottom),
        ),
        LeftTop => (near(0.0, margins.left), near(0.0, margins.top)),
        LeftBottom => (
            near(0.0, margins.left),
            far(window_height, tip_height, margins.bottom),
        ),
        RightTop => (
            far(window_width, tip_width, margins.right),
            near(0.0, margins.top),
        ),
        RightBottom => (
            far(window_width, tip_width, margins.right),
            far(window_height, tip_height, margins.bottom),
        ),
        Center => (center_x, center_y),
    }
}

fn effective_tail_placement(
    placement: TeachingTipPlacementMode,
    target_present: bool,
    visibility: TeachingTipTailVisibility,
) -> TeachingTipPlacementMode {
    if visibility == TeachingTipTailVisibility::Collapsed
        || (!target_present && visibility != TeachingTipTailVisibility::Visible)
    {
        TeachingTipPlacementMode::Auto
    } else {
        placement
    }
}

fn effective_hero_placement(
    tail: TeachingTipPlacementMode,
    setting: TeachingTipHeroContentPlacementMode,
) -> TeachingTipHeroContentPlacementMode {
    use TeachingTipHeroContentPlacementMode as Hero;
    use TeachingTipPlacementMode as Placement;
    match setting {
        Hero::Auto => match tail {
            Placement::Bottom
            | Placement::BottomLeft
            | Placement::BottomRight
            | Placement::LeftBottom
            | Placement::RightBottom => Hero::Bottom,
            _ => Hero::Top,
        },
        other => other,
    }
}

fn pivot_for(tail: TeachingTipPlacementMode, width: f32, height: f32) -> (f32, f32) {
    use TeachingTipPlacementMode::*;
    let short = TAIL_SHORT_SIDE;
    let edge = TAIL_SHORT_SIDE + TAIL_MARGIN + 1.0;
    match tail {
        Auto => (width / 2.0, height / 2.0),
        Top => (width / 2.0, height - short),
        Bottom => (width / 2.0, short),
        Left => (width - short, height / 2.0),
        Right => (short, height / 2.0),
        TopRight => (edge, height - short),
        TopLeft => (width - edge, height - short),
        BottomRight => (edge, short),
        BottomLeft => (width - edge, short),
        LeftTop => (width - short, height - edge),
        LeftBottom => (width - short, edge),
        RightTop => (short, height - edge),
        RightBottom => (short, edge),
        Center => (width / 2.0, height - short),
    }
}

fn expand_start_scale(width: f32, height: f32) -> (f32, f32) {
    let width = if width > 0.0 { width } else { DEFAULT_TIP_SIZE };
    let height = if height > 0.0 {
        height
    } else {
        DEFAULT_TIP_SIZE
    };
    (0.01_f32.min(20.0 / width), 0.01_f32.min(20.0 / height))
}

fn contract_end_scale(width: f32, height: f32) -> (f32, f32) {
    let width = if width > 0.0 { width } else { DEFAULT_TIP_SIZE };
    let height = if height > 0.0 {
        height
    } else {
        DEFAULT_TIP_SIZE
    };
    (20.0 / width, 20.0 / height)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TailBox {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

fn tail_box(mode: TeachingTipPlacementMode, size: Size<Points>) -> Option<TailBox> {
    use TeachingTipPlacementMode::*;
    let width = size.width.0;
    let height = size.height.0;
    let long = TAIL_LONG_SIDE_ACTUAL;
    let short = TAIL_MARGIN;
    let edge_offset = TAIL_SHORT_SIDE + TAIL_MARGIN; // 18
    let horizontal_center = width / 2.0 - long / 2.0;
    let vertical_center = height / 2.0 - long / 2.0;
    let top_tail_y = height - short; // 10 high tail at the bottom edge
    let side_tail_x = width - short; // 10 wide tail at the right edge
    let top_left_x = width - edge_offset - long;
    let edge_y = height - edge_offset - long;
    let boxed = |x, y, w, h| {
        Some(TailBox {
            x,
            y,
            width: w,
            height: h,
        })
    };
    match mode {
        Auto => None,
        Top => boxed(horizontal_center, top_tail_y, long, short),
        TopRight => boxed(edge_offset, top_tail_y, long, short),
        TopLeft => boxed(top_left_x, top_tail_y, long, short),
        Bottom => boxed(horizontal_center, 0.0, long, short),
        BottomRight => boxed(edge_offset, 0.0, long, short),
        BottomLeft => boxed(top_left_x, 0.0, long, short),
        Left => boxed(side_tail_x, vertical_center, short, long),
        LeftTop => boxed(side_tail_x, edge_y, short, long),
        LeftBottom => boxed(side_tail_x, edge_offset, short, long),
        Right => boxed(0.0, vertical_center, short, long),
        RightTop => boxed(0.0, edge_y, short, long),
        RightBottom => boxed(0.0, edge_offset, short, long),
        Center => boxed(horizontal_center, top_tail_y, long, short),
    }
}

fn svg_paint(color: Hsla) -> (String, f32) {
    let rgb = color.to_rgb();
    (
        format!(
            "rgb({},{},{})",
            (rgb.r * 255.0).round() as u8,
            (rgb.g * 255.0).round() as u8,
            (rgb.b * 255.0).round() as u8
        ),
        rgb.a,
    )
}

fn tail_markup(mode: TeachingTipPlacementMode, fill: Hsla, stroke: Hsla) -> String {
    use TeachingTipPlacementMode::*;
    // The fill keeps the official 2 DIP overlap into the content root so it
    // covers the card border under the tail, while the stroke stops at the
    // outer edge of that border (8 DIP from the tip) instead of continuing
    // into the card interior, which would leave a notch at the junction.
    let (view_box, polygon, path) = match mode {
        Top | TopRight | TopLeft | Center => {
            ("0 0 20 10", "0,0 10,10 20,0", "M2.083 2 L10 9.5 L17.917 2")
        }
        Bottom | BottomRight | BottomLeft => {
            ("0 0 20 10", "0,10 10,0 20,10", "M2.083 8 L10 0.5 L17.917 8")
        }
        Left | LeftTop | LeftBottom => {
            ("0 0 10 20", "0,0 10,10 0,20", "M2 2.083 L9.5 10 L2 17.917")
        }
        Right | RightTop | RightBottom => {
            ("0 0 10 20", "10,0 0,10 10,20", "M8 2.083 L0.5 10 L8 17.917")
        }
        Auto => return String::new(),
    };
    let (fill_rgb, fill_alpha) = svg_paint(fill);
    let (stroke_rgb, stroke_alpha) = svg_paint(stroke);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{view_box}\" preserveAspectRatio=\"none\">\
         <polygon points=\"{polygon}\" fill=\"{fill_rgb}\" fill-opacity=\"{fill_alpha:.3}\"/>\
         <path d=\"{path}\" fill=\"none\" stroke=\"{stroke_rgb}\" stroke-opacity=\"{stroke_alpha:.3}\" \
         stroke-width=\"1\" stroke-linejoin=\"miter\"/></svg>"
    )
}
