//! WinUI's `Popup`: one child shown above the window's content, optionally
//! light-dismissed, placed against a target and animated with
//! [`PopupThemeTransition`].
//!
//! `Popup` has no template of its own and no default transition, as in WinUI:
//! [`PopupSettings::transition`] is `None` unless set. Placement follows
//! `Popup::SetPositionFromPlacement`: the popup is laid out at its layout
//! position plus its offsets when no placement calculation applies, and
//! otherwise against its target's bounds, flipping the major side and the
//! justification when the requested side leaves the window; the offsets are
//! added after the flip, at arrange time. The light-dismiss layer follows
//! `CPopup`'s overlay (`PopupLightDismissOverlayBackground`,
//! `SmokeFillColorDefault`). The popup is hosted by an overlay in the window,
//! so it stays inside the window and follows its anchor as it moves.

use std::rc::Rc;

use nsh_core::{
    element::{after_render, element_ref, layout_rtl, overlay, watch_measure},
    prelude::*,
};

use super::menu_state::menu_state;
use crate::{
    FluentTheme,
    theme::{Palette, shade},
};

/// WinUI's `PopupThemeTransition`: a 367 ms slide along the given curve
/// (0.1, 0.9, 0.2, 1.0), and a fade in after an 83 ms hold; the hide
/// storyboard holds the translation at zero and fades out in 83 ms.
const SHOW_TRANSLATE_MS: f32 = 367.0;
const SHOW_OPACITY_MS: f32 = 83.0;
const SHOW_OPACITY_DELAY_MS: u64 = 83;
const HIDE_OPACITY_MS: f32 = 83.0;
const SHOW_CURVE: Easing = Easing::Bezier(0.1, 0.9, 0.2, 1.0);

/// `SmokeFillColorDefault` (`#4D000000`), the fill of
/// `PopupLightDismissOverlayBackground`.
const SMOKE_ALPHA: f32 = 77.0 / 255.0;

#[cfg(test)]
mod tests;

/// `PopupPlacementMode`: where a popup opens relative to its
/// `PlacementTarget`.
///
/// `Left`/`Right` are flow-direction relative: in a right-to-left layout
/// they mirror physically, as WinUI's `GetMajorPlacementFromPlacement` does.
/// Edge-aligned modes line the popup's edge with the target's edge on the
/// opposite axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupPlacementMode {
    /// At the popup's layout position plus its offsets; no placement
    /// calculation, even with a `PlacementTarget`.
    #[default]
    Auto,
    /// Centered above the target.
    Top,
    /// Centered below the target.
    Bottom,
    /// Centered to the left of the target.
    Left,
    /// Centered to the right of the target.
    Right,
    /// Above the target, aligned with its left edge.
    TopEdgeAlignedLeft,
    /// Above the target, aligned with its right edge.
    TopEdgeAlignedRight,
    /// Below the target, aligned with its left edge.
    BottomEdgeAlignedLeft,
    /// Below the target, aligned with its right edge.
    BottomEdgeAlignedRight,
    /// Left of the target, aligned with its top edge.
    LeftEdgeAlignedTop,
    /// Left of the target, aligned with its bottom edge.
    LeftEdgeAlignedBottom,
    /// Right of the target, aligned with its top edge.
    RightEdgeAlignedTop,
    /// Right of the target, aligned with its bottom edge.
    RightEdgeAlignedBottom,
}

/// `LightDismissOverlayMode`: whether the light-dismiss layer paints the
/// smoke overlay behind the popup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightDismissOverlayMode {
    /// Shown only where WinUI shows it by default: on Xbox. On the desktops
    /// this behaves like [`Self::Off`].
    #[default]
    Auto,
    /// Shown while the popup is light-dismiss enabled: `#4D000000` in light
    /// and dark, the system window color in high contrast.
    On,
    /// Never shown.
    Off,
}

/// `PopupThemeTransition`: the show/hide transition of a popup's child.
///
/// On show the child starts displaced by the offsets and slides to rest over
/// 367 ms while fading in after an 83 ms hold; on hide it does not translate
/// and fades out over 83 ms. The offsets are read when the popup opens, so
/// they may follow props.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupThemeTransition {
    /// `FromHorizontalOffset`: the starting horizontal displacement, in DIP.
    pub from_horizontal_offset: Prop<f32>,
    /// `FromVerticalOffset`: the starting vertical displacement, in DIP.
    pub from_vertical_offset: Prop<f32>,
}

impl Default for PopupThemeTransition {
    fn default() -> Self {
        Self {
            from_horizontal_offset: Prop::from(0.0),
            from_vertical_offset: Prop::from(0.0),
        }
    }
}

impl PopupThemeTransition {
    /// WinUI's defaults: no displacement, a fade only.
    pub fn new() -> Self {
        Self::default()
    }

    /// `FromHorizontalOffset`.
    pub fn from_horizontal_offset(mut self, offset: impl Into<Prop<f32>>) -> Self {
        self.from_horizontal_offset = offset.into();
        self
    }

    /// `FromVerticalOffset`.
    pub fn from_vertical_offset(mut self, offset: impl Into<Prop<f32>>) -> Self {
        self.from_vertical_offset = offset.into();
        self
    }
}

/// WinUI `Popup`'s properties beyond `IsOpen` and the open-state callback.
///
/// Every field is a [`Prop`] and may follow app state. The defaults are
/// WinUI's: no target, `Auto` placement, zero offsets, light dismiss off,
/// `Auto` overlay mode, no transition and no focus-return override.
#[derive(Clone, Copy)]
pub struct PopupSettings {
    /// `PlacementTarget`: the element the popup is placed against when
    /// [`Self::desired_placement`] is not `Auto`. It must be mounted before
    /// the popup opens.
    pub placement_target: Prop<Option<ElementRef>>,
    /// `DesiredPlacement`.
    pub desired_placement: Prop<PopupPlacementMode>,
    /// `HorizontalOffset`: added to the popup's position.
    pub horizontal_offset: Prop<f32>,
    /// `VerticalOffset`: added to the popup's position.
    pub vertical_offset: Prop<f32>,
    /// `IsLightDismissEnabled`: an outside press or Escape closes the popup,
    /// the outside press is consumed, and focus moves into the popup and
    /// returns when it closes.
    pub light_dismiss: Prop<bool>,
    /// `LightDismissOverlayMode`: the smoke behind a light-dismiss popup.
    pub light_dismiss_overlay: Prop<LightDismissOverlayMode>,
    /// `ChildTransitions`' `PopupThemeTransition`. `None` (WinUI's default)
    /// opens and closes without animation.
    pub transition: Prop<Option<PopupThemeTransition>>,
    /// NSH extension: where focus returns when a light-dismiss popup closes.
    /// `None` falls back to [`Self::placement_target`]. WinUI restores the
    /// previously focused element, which NSH cannot query; set this when
    /// focus should return to a control other than the placement target.
    pub focus_return: Prop<Option<ElementRef>>,
}

impl Default for PopupSettings {
    fn default() -> Self {
        Self {
            placement_target: Prop::from(None),
            desired_placement: Prop::from(PopupPlacementMode::Auto),
            horizontal_offset: Prop::from(0.0),
            vertical_offset: Prop::from(0.0),
            light_dismiss: Prop::from(false),
            light_dismiss_overlay: Prop::from(LightDismissOverlayMode::Auto),
            transition: Prop::from(None),
            focus_return: Prop::from(None),
        }
    }
}

impl PopupSettings {
    /// WinUI's defaults: no target, `Auto`, zero offsets, light dismiss off,
    /// `Auto` overlay, no transition, no focus-return override.
    pub fn new() -> Self {
        Self::default()
    }

    /// `PlacementTarget`.
    pub fn placement_target(mut self, target: impl Into<Prop<Option<ElementRef>>>) -> Self {
        self.placement_target = target.into();
        self
    }

    /// `DesiredPlacement`.
    pub fn desired_placement(mut self, placement: impl Into<Prop<PopupPlacementMode>>) -> Self {
        self.desired_placement = placement.into();
        self
    }

    /// `HorizontalOffset`.
    pub fn horizontal_offset(mut self, offset: impl Into<Prop<f32>>) -> Self {
        self.horizontal_offset = offset.into();
        self
    }

    /// `VerticalOffset`.
    pub fn vertical_offset(mut self, offset: impl Into<Prop<f32>>) -> Self {
        self.vertical_offset = offset.into();
        self
    }

    /// `HorizontalOffset` and `VerticalOffset` together.
    pub fn offsets(self, horizontal: impl Into<Prop<f32>>, vertical: impl Into<Prop<f32>>) -> Self {
        self.horizontal_offset(horizontal).vertical_offset(vertical)
    }

    /// `IsLightDismissEnabled`.
    pub fn light_dismiss(mut self, enabled: impl Into<Prop<bool>>) -> Self {
        self.light_dismiss = enabled.into();
        self
    }

    /// `LightDismissOverlayMode`.
    pub fn light_dismiss_overlay(mut self, mode: impl Into<Prop<LightDismissOverlayMode>>) -> Self {
        self.light_dismiss_overlay = mode.into();
        self
    }

    /// `ChildTransitions`' `PopupThemeTransition`.
    pub fn transition(mut self, transition: impl Into<Prop<Option<PopupThemeTransition>>>) -> Self {
        self.transition = transition.into();
        self
    }

    /// Where focus returns when a light-dismiss popup closes; `None` uses
    /// [`Self::placement_target`].
    pub fn focus_return(mut self, target: impl Into<Prop<Option<ElementRef>>>) -> Self {
        self.focus_return = target.into();
        self
    }
}

/// WinUI `Popup`'s events. Callbacks run on the UI thread when the popup
/// opens or closes, and when the actual placement changes.
#[derive(Clone, Default)]
pub struct PopupEvents {
    opened: Option<Rc<dyn Fn()>>,
    closed: Option<Rc<dyn Fn()>>,
    actual_placement_changed: Option<Rc<dyn Fn(PopupPlacementMode)>>,
}

impl PopupEvents {
    /// No listeners.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Opened`: the popup opened (also when it starts open).
    pub fn opened(mut self, listener: impl Fn() + 'static) -> Self {
        self.opened = Some(Rc::new(listener));
        self
    }

    /// `Closed`: the popup closed, at the start of its hide transition.
    pub fn closed(mut self, listener: impl Fn() + 'static) -> Self {
        self.closed = Some(Rc::new(listener));
        self
    }

    /// `ActualPlacementChanged`: the placed side changed. With `Auto`
    /// placement this stays `Auto`, as in WinUI.
    pub fn actual_placement_changed(
        mut self,
        listener: impl Fn(PopupPlacementMode) + 'static,
    ) -> Self {
        self.actual_placement_changed = Some(Rc::new(listener));
        self
    }
}

/// The physical major side of a WinUI placement, as
/// `GetMajorPlacementFromPlacement` returns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MajorSide {
    Top,
    Bottom,
    Left,
    Right,
}

/// The physical justification along the cross axis, as
/// `GetJustificationFromPlacement` returns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Justification {
    Left,
    Right,
    HorizontalCenter,
    Top,
    Bottom,
    VerticalCenter,
}

/// The physical major side for `placement`, or `None` for `Auto`.
///
/// `Left`/`Right` mirror in a right-to-left layout; `Top`/`Bottom` do not.
fn major_side(placement: PopupPlacementMode, rtl: bool) -> Option<MajorSide> {
    use PopupPlacementMode::*;
    Some(match placement {
        Auto => return None,
        Top | TopEdgeAlignedLeft | TopEdgeAlignedRight => MajorSide::Top,
        Bottom | BottomEdgeAlignedLeft | BottomEdgeAlignedRight => MajorSide::Bottom,
        Left | LeftEdgeAlignedTop | LeftEdgeAlignedBottom => {
            if rtl {
                MajorSide::Right
            } else {
                MajorSide::Left
            }
        }
        Right | RightEdgeAlignedTop | RightEdgeAlignedBottom => {
            if rtl {
                MajorSide::Left
            } else {
                MajorSide::Right
            }
        }
    })
}

/// The physical justification for a non-`Auto` placement.
fn justification(placement: PopupPlacementMode, rtl: bool) -> Justification {
    use PopupPlacementMode::*;
    match placement {
        Top | Bottom | Auto => Justification::HorizontalCenter,
        Left | Right => Justification::VerticalCenter,
        TopEdgeAlignedLeft | BottomEdgeAlignedLeft => {
            if rtl {
                Justification::Right
            } else {
                Justification::Left
            }
        }
        TopEdgeAlignedRight | BottomEdgeAlignedRight => {
            if rtl {
                Justification::Left
            } else {
                Justification::Right
            }
        }
        LeftEdgeAlignedTop | RightEdgeAlignedTop => Justification::Top,
        LeftEdgeAlignedBottom | RightEdgeAlignedBottom => Justification::Bottom,
    }
}

/// The WinUI placement for a physical major side and justification, as
/// `GetPlacementFromMajorPlacementAndJustification` returns it.
fn placement_from(major: MajorSide, justify: Justification, rtl: bool) -> PopupPlacementMode {
    use PopupPlacementMode::*;
    let ltr = !rtl;
    match major {
        MajorSide::Top => match justify {
            Justification::HorizontalCenter => Top,
            Justification::Left if ltr => TopEdgeAlignedLeft,
            Justification::Left => TopEdgeAlignedRight,
            Justification::Right if ltr => TopEdgeAlignedRight,
            Justification::Right => TopEdgeAlignedLeft,
            _ => Top,
        },
        MajorSide::Bottom => match justify {
            Justification::HorizontalCenter => Bottom,
            Justification::Left if ltr => BottomEdgeAlignedLeft,
            Justification::Left => BottomEdgeAlignedRight,
            Justification::Right if ltr => BottomEdgeAlignedRight,
            Justification::Right => BottomEdgeAlignedLeft,
            _ => Bottom,
        },
        MajorSide::Left if ltr => match justify {
            Justification::VerticalCenter => Left,
            Justification::Top => LeftEdgeAlignedTop,
            _ => LeftEdgeAlignedBottom,
        },
        MajorSide::Left => match justify {
            Justification::VerticalCenter => Right,
            Justification::Top => RightEdgeAlignedTop,
            _ => RightEdgeAlignedBottom,
        },
        MajorSide::Right if ltr => match justify {
            Justification::VerticalCenter => Right,
            Justification::Top => RightEdgeAlignedTop,
            _ => RightEdgeAlignedBottom,
        },
        MajorSide::Right => match justify {
            Justification::VerticalCenter => Left,
            Justification::Top => LeftEdgeAlignedTop,
            _ => LeftEdgeAlignedBottom,
        },
    }
}

/// The position `SetPositionFromMajorPlacementAndJustification` computes.
fn base_position(
    major: MajorSide,
    justify: Justification,
    target: (f32, f32, f32, f32),
    child: (f32, f32),
) -> (f32, f32) {
    let (tx, ty, tw, th) = target;
    let (cw, ch) = child;
    let mut x = 0.0;
    let mut y = 0.0;
    match major {
        MajorSide::Top => y = ty - ch,
        MajorSide::Bottom => y = ty + th,
        MajorSide::Left => x = tx - cw,
        MajorSide::Right => x = tx + tw,
    }
    match justify {
        Justification::Left => x = tx,
        Justification::Right => x = tx + tw - cw,
        Justification::HorizontalCenter => x = tx + tw / 2.0 - cw / 2.0,
        Justification::Top => y = ty,
        Justification::Bottom => y = ty + th - ch,
        Justification::VerticalCenter => y = ty + th / 2.0 - ch / 2.0,
    }
    (x, y)
}

/// `FlipMajorPlacementAndJustificationIfOutOfBounds`: flips the major side
/// and the justification when the popup leaves `root` on that axis.
fn flip_if_out_of_bounds(
    major: &mut MajorSide,
    justify: &mut Justification,
    position: (f32, f32),
    child: (f32, f32),
    root: (f32, f32),
) -> bool {
    let mut changed = false;
    let (x, y) = position;
    let (cw, ch) = child;
    if x + cw > root.0 {
        if *major == MajorSide::Right {
            *major = MajorSide::Left;
            changed = true;
        }
        if *justify == Justification::Left {
            *justify = Justification::Right;
            changed = true;
        }
    } else if x < 0.0 {
        if *major == MajorSide::Left {
            *major = MajorSide::Right;
            changed = true;
        }
        if *justify == Justification::Right {
            *justify = Justification::Left;
            changed = true;
        }
    }
    if y < 0.0 {
        if *major == MajorSide::Top {
            *major = MajorSide::Bottom;
            changed = true;
        }
        if *justify == Justification::Bottom {
            *justify = Justification::Top;
            changed = true;
        }
    } else if y + ch > root.1 {
        if *major == MajorSide::Bottom {
            *major = MajorSide::Top;
            changed = true;
        }
        if *justify == Justification::Top {
            *justify = Justification::Bottom;
            changed = true;
        }
    }
    changed
}

/// Where the popup is laid out, and its `ActualPlacement`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PlacementResult {
    x: f32,
    y: f32,
    actual: PopupPlacementMode,
}

/// WinUI's `SetPositionFromPlacement` and `ArrangeOverride`.
///
/// `target` is the placement target's bounds in root coordinates, or `None`
/// when no placement calculation applies (`Auto`, no target, or the target
/// is not mounted): the child is laid out at its declaration's position plus
/// the offsets. Otherwise the popup is placed against `target`, flipping
/// twice as WinUI does when a side leaves `root`; `offsets` are added after
/// the placement and do not take part in the flip, as WinUI adds them at
/// arrange time. The child's size of zero skips the calculation.
#[allow(clippy::too_many_arguments)]
fn place_popup(
    desired: PopupPlacementMode,
    rtl: bool,
    target: Option<(f32, f32, f32, f32)>,
    declaration: (f32, f32),
    child: (f32, f32),
    root: (f32, f32),
    offsets: (f32, f32),
) -> PlacementResult {
    let at_declaration = || PlacementResult {
        x: declaration.0 + offsets.0,
        y: declaration.1 + offsets.1,
        actual: desired,
    };
    let Some(target) = target else {
        return at_declaration();
    };
    if child.0 <= 0.0 || child.1 <= 0.0 {
        return at_declaration();
    }
    let Some(mut major) = major_side(desired, rtl) else {
        return at_declaration();
    };
    let mut justify = justification(desired, rtl);
    let mut position = base_position(major, justify, target, child);
    if flip_if_out_of_bounds(&mut major, &mut justify, position, child, root) {
        position = base_position(major, justify, target, child);
        if flip_if_out_of_bounds(&mut major, &mut justify, position, child, root) {
            position = base_position(major, justify, target, child);
        }
    }
    PlacementResult {
        x: position.0 + offsets.0,
        y: position.1 + offsets.1,
        actual: placement_from(major, justify, rtl),
    }
}

/// `PopupLightDismissOverlayBackground` for the overlay mode: visible only
/// with `On` (and, in WinUI's `Auto`, on Xbox, which NSH desktops are not).
fn overlay_fill(palette: Palette, mode: LightDismissOverlayMode) -> AdaptiveColor {
    match mode {
        LightDismissOverlayMode::On => {
            if palette.high_contrast {
                palette.surface
            } else {
                AdaptiveColor::new(shade(SMOKE_ALPHA), shade(SMOKE_ALPHA))
            }
        }
        LightDismissOverlayMode::Auto | LightDismissOverlayMode::Off => AdaptiveColor::TRANSPARENT,
    }
}

/// WinUI's `Popup` with a controlled `IsOpen`.
///
/// `open` is the value shown; requests to change it (the light-dismiss
/// layer, Escape, or the content) call `on_open_change` first, and the
/// caller owns the value. The popup takes no layout room and renders
/// `child` only while open. With [`PopupSettings::transition`] set it plays
/// WinUI's `PopupThemeTransition` and honours reduced motion.
///
/// `child` is built while the popup is open; keep its controls' state in
/// signals if it must survive a close.
pub fn fluent_popup(
    open: impl Into<Prop<bool>>,
    settings: PopupSettings,
    on_open_change: impl Fn(bool) + 'static,
    child: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    let open: Prop<bool> = open.into();
    let controlled: Prop<Option<bool>> = computed(move || Some(open.get())).into();
    fluent_popup_with_events(
        controlled,
        false,
        on_open_change,
        settings,
        PopupEvents::default(),
        child,
    )
}

/// [`fluent_popup`] with controlled or initially open state, like a menu
/// button: `open` is the controlled value, and `None` lets the popup keep
/// its own state, starting from `default_open`.
pub fn fluent_popup_with_open(
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    settings: PopupSettings,
    child: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    fluent_popup_with_events(
        open,
        default_open,
        on_open_change,
        settings,
        PopupEvents::default(),
        child,
    )
}

/// [`fluent_popup_with_open`] with [`PopupEvents`].
pub fn fluent_popup_with_events(
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    settings: PopupSettings,
    events: PopupEvents,
    child: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette();
    let (is_open, change_open) = menu_state(
        open.into(),
        default_open,
        Prop::from(false),
        Rc::new(on_open_change),
    );
    let child: Rc<dyn Fn() -> AnyElement> = Rc::new(child);

    // The popup's layout position (`Auto`, or a target that is not mounted)
    // and the placement target's bounds, both in root coordinates. The popup
    // lays its child out at `left`/`top` inside a window-covering overlay, so
    // hit testing and painting agree on where the child is.
    let declaration = element_ref();
    let popup_ref = element_ref();
    let decl_x = signal(0.0_f32);
    let decl_y = signal(0.0_f32);
    let target_x = signal(0.0_f32);
    let target_y = signal(0.0_f32);
    let target_w = signal(0.0_f32);
    let target_h = signal(0.0_f32);
    let target_measured = signal(false);
    let root_w = signal(0.0_f32);
    let root_h = signal(0.0_f32);
    let child_w = signal(0.0_f32);
    let child_h = signal(0.0_f32);

    watch_measure(
        move || declaration.node(),
        move |measurement: &Measurement, root: Size<Points>| {
            decl_x.set(measurement.page.x.0);
            decl_y.set(measurement.page.y.0);
            root_w.set(root.width.0);
            root_h.set(root.height.0);
        },
    );
    watch_measure(
        move || {
            if settings.desired_placement.get_untracked() == PopupPlacementMode::Auto {
                return None;
            }
            settings
                .placement_target
                .get_untracked()
                .and_then(|target| target.node())
        },
        move |measurement: &Measurement, root: Size<Points>| {
            target_x.set(measurement.page.x.0);
            target_y.set(measurement.page.y.0);
            target_w.set(measurement.frame.size.width.0);
            target_h.set(measurement.frame.size.height.0);
            target_measured.set(true);
            root_w.set(root.width.0);
            root_h.set(root.height.0);
        },
    );

    let placement: Prop<PlacementResult> = computed(move || {
        let desired = settings.desired_placement.get();
        let rtl = layout_rtl();
        let target = if desired != PopupPlacementMode::Auto
            && settings
                .placement_target
                .get()
                .and_then(|target| target.node())
                .is_some()
            && target_measured.get()
        {
            Some((
                target_x.get(),
                target_y.get(),
                target_w.get(),
                target_h.get(),
            ))
        } else {
            None
        };
        place_popup(
            desired,
            rtl,
            target,
            (decl_x.get(), decl_y.get()),
            (child_w.get(), child_h.get()),
            (root_w.get(), root_h.get()),
            (
                settings.horizontal_offset.get(),
                settings.vertical_offset.get(),
            ),
        )
    })
    .into();

    let initial_open = is_open.get_untracked();
    let initial_instant = initial_open
        && (settings.transition.get_untracked().is_none() || untracked(|| theme.reduced_motion()));
    let mounted = signal(initial_open);
    let closing = signal(false);
    let positioned = signal(initial_instant);
    let took_focus = signal(false);
    let x = animated_value(0.0);
    let y = animated_value(0.0);
    let opacity = animated_value(f32::from(initial_instant));
    let generation = signal(0u64);
    let was_open = signal(false);
    let actual = signal(PopupPlacementMode::Auto);

    // WinUI returns focus to the element that had it before opening; NSH has
    // no query for that, so `focus_return` (or the placement target) names
    // it. Without one, focus leaves the popup as it unmounts.
    let return_focus = move || {
        if !took_focus.get_untracked() {
            return;
        }
        took_focus.set(false);
        match settings
            .focus_return
            .get_untracked()
            .or_else(|| settings.placement_target.get_untracked())
        {
            Some(target) => target.focus_back(popup_ref),
            None => popup_ref.blur(),
        }
    };

    {
        let opened = events.opened.clone();
        let closed = events.closed.clone();
        effect(move || {
            let open = is_open.get();
            let was = was_open.get_untracked();
            if open == was {
                return;
            }
            was_open.set(open);
            let reduced = untracked(|| theme.reduced_motion());
            let id = generation.get_untracked().wrapping_add(1);
            generation.set(id);
            if open {
                let was_closing = closing.get_untracked();
                mounted.set(true);
                closing.set(false);
                x.stop();
                y.stop();
                opacity.stop();
                if settings.light_dismiss.get_untracked() {
                    took_focus.set(true);
                    if let Some(target) = settings
                        .focus_return
                        .get_untracked()
                        .or_else(|| settings.placement_target.get_untracked())
                    {
                        target.focus_back_origin();
                    }
                    after_render(move || popup_ref.focus());
                } else {
                    took_focus.set(false);
                }
                let transition = settings.transition.get_untracked().filter(|_| !reduced);
                match transition {
                    None => {
                        positioned.set(true);
                        x.set(0.0);
                        y.set(0.0);
                        opacity.set(1.0);
                    }
                    // PopupThemeTransition interrupted while hiding: continue
                    // from the live values towards the shown state.
                    Some(_) if was_closing => {
                        x.timing(0.0, SHOW_TRANSLATE_MS, SHOW_CURVE);
                        y.timing(0.0, SHOW_TRANSLATE_MS, SHOW_CURVE);
                        opacity.timing(1.0, SHOW_OPACITY_MS, Easing::Linear);
                    }
                    Some(transition) => {
                        positioned.set(false);
                        x.set(transition.from_horizontal_offset.get_untracked());
                        y.set(transition.from_vertical_offset.get_untracked());
                        opacity.set(0.0);
                    }
                }
                if let Some(listener) = &opened {
                    listener();
                }
            } else {
                x.stop();
                y.stop();
                opacity.stop();
                let instant = reduced || settings.transition.get_untracked().is_none();
                if instant {
                    // Keep the overlay mounted through this commit so focus can
                    // return from it; the next commit unmounts it. A reopen in
                    // the Closed callback bumps the generation first: that
                    // close's focus return and unmount no longer apply.
                    closing.set(true);
                    x.set(0.0);
                    y.set(0.0);
                    after_render(move || {
                        if is_open.get_untracked() {
                            return;
                        }
                        return_focus();
                        if generation.get_untracked() == id && closing.get_untracked() {
                            closing.set(false);
                            positioned.set(false);
                            mounted.set(false);
                            opacity.set(0.0);
                        }
                    });
                } else {
                    // PopupThemeTransition's hide storyboard holds translation
                    // at zero: an interrupted slide settles before the fade.
                    x.set(0.0);
                    y.set(0.0);
                    closing.set(true);
                    let end = opacity.timing(0.0, HIDE_OPACITY_MS, Easing::Linear);
                    after_render(move || {
                        if !is_open.get_untracked() {
                            return_focus();
                        }
                    });
                    spawn(async move {
                        if end.await && generation.get_untracked() == id && closing.get_untracked()
                        {
                            closing.set(false);
                            positioned.set(false);
                            mounted.set(false);
                        }
                    });
                }
                if let Some(listener) = &closed {
                    listener();
                }
            }
        });
    }

    // `ActualPlacementChanged`: WinUI raises it while open when the placed
    // side differs from the last one reported.
    {
        let listener = events.actual_placement_changed.clone();
        effect(move || {
            let result = placement.get();
            if !is_open.get() || closing.get_untracked() {
                return;
            }
            if result.actual != actual.get_untracked() {
                actual.set(result.actual);
                if let Some(listener) = &listener {
                    listener(result.actual);
                }
            }
        });
    }

    // Turning reduced motion on while open or closing snaps to the end state.
    effect(move || {
        if !theme.reduced_motion() {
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

    let build_overlay: Rc<dyn Fn(bool) -> AnyElement> = {
        let child = Rc::clone(&child);
        Rc::new(move |light_dismiss: bool| {
            let child = Rc::clone(&child);
            let mut surface = overlay()
                .inset_0()
                .closing(closing)
                .pointer_events(move || {
                    if closing.get() {
                        PointerEvents::None
                    } else {
                        PointerEvents::BoxNone
                    }
                });
            if light_dismiss {
                surface = surface.on_cancel(move || change_open(false));
            }
            surface
                .child(
                    view()
                        .absolute()
                        .left(move || px(placement.get().x))
                        .top(move || px(placement.get().y))
                        .child(
                            view()
                                .element_ref(&popup_ref)
                                .focusable(move || settings.light_dismiss.get())
                                .child(
                                    view()
                                        .bind_translate_x(&x)
                                        .bind_translate_y(&y)
                                        .bind_opacity(&opacity)
                                        .on_layout(move |area: &Bounds<Points>| {
                                            let w = area.size.width.0;
                                            let h = area.size.height.0;
                                            if (child_w.get_untracked() - w).abs() > 0.01 {
                                                child_w.set(w);
                                            }
                                            if (child_h.get_untracked() - h).abs() > 0.01 {
                                                child_h.set(h);
                                            }
                                            if !positioned.get_untracked() && w > 0.0 && h > 0.0 {
                                                positioned.set(true);
                                                if is_open.get_untracked()
                                                    && !closing.get_untracked()
                                                {
                                                    let transition = settings
                                                        .transition
                                                        .get_untracked()
                                                        .filter(|_| {
                                                            !untracked(|| theme.reduced_motion())
                                                        });
                                                    match transition {
                                                        None => {
                                                            x.set(0.0);
                                                            y.set(0.0);
                                                            opacity.set(1.0);
                                                        }
                                                        Some(transition) => {
                                                            x.set(
                                                                transition
                                                                    .from_horizontal_offset
                                                                    .get_untracked(),
                                                            );
                                                            y.set(
                                                                transition
                                                                    .from_vertical_offset
                                                                    .get_untracked(),
                                                            );
                                                            opacity.set(0.0);
                                                            let id = generation.get_untracked();
                                                            // Both animations start from the
                                                            // same frame: the slide immediately,
                                                            // the fade after WinUI's 83 ms hold.
                                                            request_animation_frame(move |_| {
                                                                if generation.get_untracked() == id
                                                                    && is_open.get_untracked()
                                                                    && !closing.get_untracked()
                                                                {
                                                                    x.timing(
                                                                        0.0,
                                                                        SHOW_TRANSLATE_MS,
                                                                        SHOW_CURVE,
                                                                    );
                                                                    y.timing(
                                                                        0.0,
                                                                        SHOW_TRANSLATE_MS,
                                                                        SHOW_CURVE,
                                                                    );
                                                                    opacity.timing_with(
                                                                        1.0,
                                                                        Timing {
                                                                            duration_ms:
                                                                                SHOW_OPACITY_MS,
                                                                            easing: Easing::Linear,
                                                                            delay_ms:
                                                                                SHOW_OPACITY_DELAY_MS
                                                                                    as f32,
                                                                            frame_rate: None,
                                                                        },
                                                                    );
                                                                }
                                                            });
                                                        }
                                                    }
                                                }
                                            }
                                        })
                                        .child(child()),
                                ),
                        ),
                )
                .into_element()
        })
    };

    view()
        .w(px(0.0))
        .h(px(0.0))
        .child(
            view()
                .w(px(0.0))
                .h(px(0.0))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .element_ref(&declaration),
        )
        // The light-dismiss layer sits below the popup and covers the window;
        // `CPopup::Close` removes it at the start of the hide, so it does not
        // fade with the child.
        .child(when(
            move || mounted.get() && settings.light_dismiss.get() && !closing.get(),
            move || {
                overlay()
                    .inset_0()
                    .focusable(false)
                    .accessibility_elements_hidden(true)
                    .pointer_events(move || {
                        if closing.get() {
                            PointerEvents::None
                        } else {
                            PointerEvents::Auto
                        }
                    })
                    .bg(move || overlay_fill(p, settings.light_dismiss_overlay.get()))
                    .bind_opacity(&opacity)
                    .on_press(move || change_open(false))
            },
        ))
        .child(when(
            move || mounted.get(),
            move || {
                let build_true = Rc::clone(&build_overlay);
                let build_false = Rc::clone(&build_overlay);
                // A popup without light dismiss leaves Escape to the window
                // (no `on_cancel`), as WinUI's does.
                when(
                    move || settings.light_dismiss.get(),
                    move || build_true(true),
                )
                .otherwise(move || build_false(false))
            },
        ))
}
