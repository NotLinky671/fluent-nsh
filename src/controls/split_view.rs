//! WinUI's `SplitView`: a pane beside or over content with four display
//! modes, a compact rail and light dismiss.
//!
//! The template, theme tokens, state setters and all sixteen
//! `DisplayModeStates` transition storyboards come from WinUI's
//! `SplitView.xaml` and `SplitView_themeresources.xaml`; the event order,
//! focus movement, light-dismiss paths and size-change closing come from
//! `SplitView.cpp` and `SplitView_Partial.cpp`.
//!
//! WinUI animates three channels of the template: the pane's
//! `RenderTransform.TranslateX`, the `PaneClipRectangle` geometry's
//! `TranslateX`, the content's `ContentTransform.TranslateX` and the
//! light-dismiss layer's opacity. This implementation evaluates those
//! channels in screen space ([`Frame`]) each frame: the space the pane takes
//! from the content, the content's translation, the pane's translation, the
//! width of the pane still visible from its outer edge, and the overlay
//! scrim's opacity. Layout columns change instantly with the new state, as
//! WinUI's storyboards do (the space channel jumps at the start of a
//! transition; content and pane translations then carry the motion).
//!
//! Timing and curves match the storyboards: 350 ms and 120 ms with
//! `0.1,0.9 0.2,1.0` for overlay panes, 200 ms and 100 ms with
//! `0.0,0.35 0.15,1.0` for inline panes (200 ms when closing a compact inline
//! pane to its rail). Reduced motion cuts to each settled pose. Opening from
//! a settled state starts from the storyboard's start pose; closing starts
//! from the live pose, since WinUI's close storyboards animate from the
//! current value. `PaneOpening`/`PaneOpened` and `PaneClosing`/`PaneClosed`
//! fire around the transition as in WinUI, where `CurrentStateChanged` fires
//! just as the new storyboard begins rather than when it ends.
//!
//! Differences from WinUI, in `docs/controls/split-view.md`: NSH has no
//! "first focusable descendant" query, so an open light-dismissible pane
//! makes its pane root the focus stop instead of focusing the first focusable
//! control inside the pane; there is no Tab trap, no gamepad directional
//! focus navigation, no outer dismiss layer around the SplitView's bounds
//! (only the scrim, Escape and a size change light-dismiss), and no back
//! button integration. `OpenPaneLength = Auto` uses the pane root's natural
//! width, which includes its border thickness.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use nsh_core::{
    ClipInset, KeyCapture, KeyEvent,
    element::{after_render, element_ref, watch_measure},
    keymap::{Key, Keystroke, Modifiers},
    prelude::*,
};

use super::border::BrushTransition;
use super::popup::LightDismissOverlayMode;
use crate::theme::{FluentTheme, Palette, shade, veil};

#[cfg(test)]
mod tests;

/// `SplitViewOpenPaneThemeLength`.
const OPEN_PANE_LENGTH: f32 = 320.0;
/// `SplitViewCompactPaneThemeLength`.
const COMPACT_PANE_LENGTH: f32 = 48.0;
/// `SplitViewLeftBorderThemeThickness`, in XAML's left, top, right, bottom
/// order: a 1 DIP border on the pane's right edge for both placements.
const DEFAULT_BORDER_RIGHT: f32 = 1.0;
/// Overlay open storyboards: `0:0:0.35` with `KeySpline="0.1,0.9 0.2,1.0"`.
const OVERLAY_OPEN_MS: f32 = 350.0;
/// Overlay close storyboards: `0:0:0.12`.
const OVERLAY_CLOSE_MS: f32 = 120.0;
/// `SplitViewPaneAnimationOpenDuration`: `0:0:0.2`.
const INLINE_OPEN_MS: f32 = 200.0;
/// `SplitViewPaneAnimationCloseDuration`: `0:0:0.1`.
const INLINE_CLOSE_MS: f32 = 100.0;
const OVERLAY_CURVE: [f32; 4] = [0.1, 0.9, 0.2, 1.0];
const INLINE_CURVE: [f32; 4] = [0.0, 0.35, 0.15, 1.0];
/// Windows Composition's longest key-frame animation: 24 days, in ms.
const MAX_TRANSITION_MS: f32 = 24.0 * 24.0 * 60.0 * 60.0 * 1000.0;
/// `SplitViewLightDismissOverlayBackground` (`#99FFFFFF` / `#99000000`, and
/// the window color at 60% in high contrast).
const SCRIM_ALPHA: f32 = 0.6;
/// `SystemControlPageBackgroundChromeLowBrush` (`#F2F2F2` / `#171717`).
const PANE_BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xf2f2f2, 0x171717);

/// WinUI `SplitViewDisplayMode`: how the pane takes space from the content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitViewDisplayMode {
    /// The pane overlays the content and light-dismisses (the default).
    #[default]
    Overlay,
    /// The pane pushes the content aside and does not light-dismiss.
    Inline,
    /// Like [`Self::Overlay`], over a 48 DIP rail that stays visible when
    /// closed.
    CompactOverlay,
    /// Like [`Self::Inline`], with a rail that stays visible when closed.
    CompactInline,
}

impl SplitViewDisplayMode {
    /// `IsLightDismissible`: `Overlay` and `CompactOverlay` close on a
    /// light-dismiss action (the scrim, Escape, or a size change).
    pub fn is_light_dismissible(self) -> bool {
        matches!(self, Self::Overlay | Self::CompactOverlay)
    }

    /// Whether a compact rail remains visible while the pane is closed.
    pub fn has_compact_rail(self) -> bool {
        matches!(self, Self::CompactOverlay | Self::CompactInline)
    }
}

/// WinUI `SplitViewPanePlacement`: which window edge the pane sits against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitViewPanePlacement {
    /// The pane sits on the left (the default).
    #[default]
    Left,
    /// The pane sits on the right.
    Right,
}

impl SplitViewPanePlacement {
    /// Sign toward the placed edge: `-1` for the left, `+1` for the right.
    fn dir(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

/// WinUI `SplitView`'s properties beyond `IsPaneOpen`, `Pane` and `Content`.
///
/// Every field is a [`Prop`] and may follow app state. The defaults are
/// WinUI's: `Overlay`, `Left`, 320 DIP open length, 48 DIP compact length,
/// the theme's pane background and transparent border brush, a 1 DIP right
/// border, square corners, `Auto` overlay mode, no focus-return override and
/// the template's 150 ms linear `BrushTransition` on the pane background.
#[derive(Clone, Copy, Debug)]
pub struct SplitViewSettings {
    /// `DisplayMode`.
    pub display_mode: Prop<SplitViewDisplayMode>,
    /// `PanePlacement`.
    pub pane_placement: Prop<SplitViewPanePlacement>,
    /// `OpenPaneLength` in DIPs. `NaN` selects `Auto`: the pane's measured
    /// width; see [`Self::auto_open_pane_length`]. Other non-positive or
    /// non-finite values behave as 0.
    pub open_pane_length: Prop<f32>,
    /// `CompactPaneLength` in DIPs, clamped to the open length.
    pub compact_pane_length: Prop<f32>,
    /// `PaneBackground`. `None` (WinUI's default) uses
    /// `SystemControlPageBackgroundChromeLowBrush`: `#F2F2F2` / `#171717`, or
    /// the window color in high contrast.
    pub pane_background: Prop<Option<AdaptiveColor>>,
    /// `BorderBrush` of the pane root. `None` uses
    /// `SystemControlForegroundTransparentBrush`: transparent, or window text
    /// in high contrast.
    pub border_brush: Prop<Option<AdaptiveColor>>,
    /// `BorderThickness`: top, right, bottom, left edges. Default: 1 DIP on
    /// the right edge.
    pub border_thickness: Prop<Edges<f32>>,
    /// `CornerRadius` of the pane root.
    pub corner_radius: Prop<Corners<f32>>,
    /// `LightDismissOverlayMode`: the scrim behind a light-dismissible pane.
    /// `Auto` shows none on desktop, as in WinUI.
    pub light_dismiss_overlay: Prop<LightDismissOverlayMode>,
    /// NSH extension: where focus returns when a light-dismissible pane
    /// closes. WinUI restores the element that had focus before the pane
    /// opened; NSH cannot query it, so set this to the control that should
    /// receive focus back. Without one, focus leaves the pane.
    pub focus_return: Prop<Option<ElementRef>>,
    /// The pane root's `BackgroundTransition`. `Some(BrushTransition::new())`
    /// is the template's 150 ms linear fade; `None` changes the background
    /// immediately.
    pub pane_background_transition: Prop<Option<BrushTransition>>,
}

impl Default for SplitViewSettings {
    fn default() -> Self {
        Self {
            display_mode: Prop::from(SplitViewDisplayMode::Overlay),
            pane_placement: Prop::from(SplitViewPanePlacement::Left),
            open_pane_length: Prop::from(OPEN_PANE_LENGTH),
            compact_pane_length: Prop::from(COMPACT_PANE_LENGTH),
            pane_background: Prop::from(None),
            border_brush: Prop::from(None),
            border_thickness: Prop::from(Edges::from([0.0, DEFAULT_BORDER_RIGHT, 0.0, 0.0])),
            corner_radius: Prop::from(Corners::all(0.0)),
            light_dismiss_overlay: Prop::from(LightDismissOverlayMode::Auto),
            focus_return: Prop::from(None),
            pane_background_transition: Prop::from(Some(BrushTransition::new())),
        }
    }
}

impl SplitViewSettings {
    /// WinUI's defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// `DisplayMode`.
    pub fn display_mode(mut self, mode: impl Into<Prop<SplitViewDisplayMode>>) -> Self {
        self.display_mode = mode.into();
        self
    }

    /// `PanePlacement`.
    pub fn pane_placement(mut self, placement: impl Into<Prop<SplitViewPanePlacement>>) -> Self {
        self.pane_placement = placement.into();
        self
    }

    /// `OpenPaneLength` in DIPs.
    pub fn open_pane_length(mut self, length: impl Into<Prop<f32>>) -> Self {
        self.open_pane_length = length.into();
        self
    }

    /// `OpenPaneLength="Auto"`: the pane takes its content's measured width.
    pub fn auto_open_pane_length(mut self) -> Self {
        self.open_pane_length = Prop::from(f32::NAN);
        self
    }

    /// `CompactPaneLength` in DIPs.
    pub fn compact_pane_length(mut self, length: impl Into<Prop<f32>>) -> Self {
        self.compact_pane_length = length.into();
        self
    }

    /// `PaneBackground`; `None` restores the theme brush.
    pub fn pane_background(mut self, background: impl Into<Prop<Option<AdaptiveColor>>>) -> Self {
        self.pane_background = background.into();
        self
    }

    /// `BorderBrush` of the pane root; `None` restores the theme brush.
    pub fn border_brush(mut self, brush: impl Into<Prop<Option<AdaptiveColor>>>) -> Self {
        self.border_brush = brush.into();
        self
    }

    /// `BorderThickness` in DIPs, with top, right, bottom and left edges.
    pub fn border_thickness(mut self, thickness: impl Into<Prop<Edges<f32>>>) -> Self {
        self.border_thickness = thickness.into();
        self
    }

    /// `BorderThickness` on every edge in DIPs.
    pub fn border_thickness_all(mut self, thickness: impl Into<Prop<f32>>) -> Self {
        let thickness = thickness.into();
        self.border_thickness = Prop::bind(move || Edges::all(thickness.get()));
        self
    }

    /// `CornerRadius` in DIPs.
    pub fn corner_radius(mut self, corners: impl Into<Prop<Corners<f32>>>) -> Self {
        self.corner_radius = corners.into();
        self
    }

    /// `CornerRadius` on every corner in DIPs.
    pub fn corner_radius_all(mut self, radius: impl Into<Prop<f32>>) -> Self {
        let radius = radius.into();
        self.corner_radius = Prop::bind(move || Corners::all(radius.get()));
        self
    }

    /// `LightDismissOverlayMode`.
    pub fn light_dismiss_overlay(mut self, mode: impl Into<Prop<LightDismissOverlayMode>>) -> Self {
        self.light_dismiss_overlay = mode.into();
        self
    }

    /// Where focus returns when a light-dismissible pane closes.
    pub fn focus_return(mut self, target: impl Into<Prop<Option<ElementRef>>>) -> Self {
        self.focus_return = target.into();
        self
    }

    /// The pane root's `BackgroundTransition`; `None` changes the background
    /// immediately.
    pub fn pane_background_transition(
        mut self,
        transition: impl Into<Prop<Option<BrushTransition>>>,
    ) -> Self {
        self.pane_background_transition = transition.into();
        self
    }
}

/// WinUI `SplitView`'s events.
///
/// `on_pane_opening`/`on_pane_opened` and `on_pane_closing`/`on_pane_closed`
/// fire in that order around a transition, as in WinUI where `PaneOpened` and
/// `PaneClosed` follow the state change just as the new storyboard begins.
/// `on_pane_closing` returns `true` to cancel: only a light-dismiss close
/// (the scrim, Escape, or a size change) honours it, as in WinUI; closing
/// because the app changed `IsPaneOpen` ignores the return value.
#[derive(Clone, Default)]
pub struct SplitViewEvents {
    pane_opening: Option<Rc<dyn Fn()>>,
    pane_opened: Option<Rc<dyn Fn()>>,
    pane_closing: Option<Rc<dyn Fn() -> bool>>,
    pane_closed: Option<Rc<dyn Fn()>>,
}

impl SplitViewEvents {
    /// No listeners.
    pub fn new() -> Self {
        Self::default()
    }

    /// `PaneOpening`: the pane is opening.
    pub fn on_pane_opening(mut self, listener: impl Fn() + 'static) -> Self {
        self.pane_opening = Some(Rc::new(listener));
        self
    }

    /// `PaneOpened`: the pane opened.
    pub fn on_pane_opened(mut self, listener: impl Fn() + 'static) -> Self {
        self.pane_opened = Some(Rc::new(listener));
        self
    }

    /// `PaneClosing`: the pane is closing; `true` cancels a light-dismiss
    /// close.
    pub fn on_pane_closing(mut self, listener: impl Fn() -> bool + 'static) -> Self {
        self.pane_closing = Some(Rc::new(listener));
        self
    }

    /// `PaneClosed`: the pane closed.
    pub fn on_pane_closed(mut self, listener: impl Fn() + 'static) -> Self {
        self.pane_closed = Some(Rc::new(listener));
        self
    }
}

/// One frame of the template's animated channels, in DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    /// Space the pane takes from the content: the content area's padding on
    /// the pane's side (the template's `ColumnDefinition` widths).
    space: f32,
    /// `ContentTransform.TranslateX`.
    content_dx: f32,
    /// `PaneTransform.TranslateX`.
    pane_x: f32,
    /// Width of the pane visible from its outer edge (`PaneClipRectangle`).
    visible: f32,
    /// `LightDismissLayer.Opacity`.
    scrim: f32,
}

/// An animated transition between two settled or live poses.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tween {
    from: Frame,
    to: Frame,
    ms: f32,
    curve: [f32; 4],
    /// Whether the pane is shown (not collapsed) when the tween starts; every
    /// open storyboard sets `PaneRoot.Visibility` to `Visible` at time zero.
    shown_at_start: bool,
    /// Whether the pane is still shown (not collapsed) when the tween ends.
    shown_at_end: bool,
    /// Whether the light-dismiss layer is visible at the start.
    scrim_live_at_start: bool,
    /// Whether the light-dismiss layer remains live when the tween ends.
    scrim_live_at_end: bool,
}

impl Tween {
    fn at(&self, elapsed_ms: f32) -> Frame {
        if elapsed_ms >= self.ms || self.ms <= 0.0 {
            return self.to;
        }
        let progress = (elapsed_ms / self.ms).clamp(0.0, 1.0);
        let eased = cubic_bezier(self.curve, progress);
        let mix = |a: f32, b: f32| a + (b - a) * eased;
        Frame {
            // Layout columns switch with the state, as WinUI's setters do;
            // the translations carry the motion.
            space: self.to.space,
            content_dx: mix(self.from.content_dx, self.to.content_dx),
            pane_x: mix(self.from.pane_x, self.to.pane_x),
            visible: mix(self.from.visible, self.to.visible),
            scrim: mix(self.from.scrim, self.to.scrim).clamp(0.0, 1.0),
        }
    }
}

/// A cubic Bézier easing `curve = [x1, y1, x2, y2]` at progress `x`.
fn cubic_bezier(curve: [f32; 4], x: f32) -> f32 {
    let [x1, y1, x2, y2] = curve;
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let sample = |t: f32, p1: f32, p2: f32| {
        let inv = 1.0 - t;
        3.0 * inv * inv * t * p1 + 3.0 * inv * t * t * p2 + t * t * t
    };
    let slope = |t: f32, p1: f32, p2: f32| {
        let inv = 1.0 - t;
        3.0 * inv * inv * p1 + 6.0 * inv * t * (p2 - p1) + 3.0 * t * t * (1.0 - p2)
    };
    let mut t = x;
    for _ in 0..8 {
        let error = sample(t, x1, x2) - x;
        if error.abs() < 1e-6 {
            break;
        }
        let derivative = slope(t, x1, x2);
        if derivative.abs() < 1e-6 {
            break;
        }
        t = (t - error / derivative).clamp(0.0, 1.0);
    }
    if (sample(t, x1, x2) - x).abs() > 1e-4 {
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..32 {
            t = 0.5 * (lo + hi);
            let value = sample(t, x1, x2);
            if (value - x).abs() < 1e-6 {
                break;
            }
            if value < x {
                lo = t;
            } else {
                hi = t;
            }
        }
    }
    sample(t, y1, y2).clamp(0.0, 1.0)
}

/// The settled pose of the four channels for `mode`, `open`, the open length
/// `o`, the compact length `c` and the placement's direction `dir` (-1 left,
/// +1 right).
fn rest_frame(
    mode: SplitViewDisplayMode,
    open: bool,
    o: f32,
    c: f32,
    placement: SplitViewPanePlacement,
) -> Frame {
    let dir = placement.dir();
    match (mode, open) {
        (SplitViewDisplayMode::Overlay, true) => Frame {
            space: 0.0,
            content_dx: 0.0,
            pane_x: 0.0,
            visible: o,
            scrim: 1.0,
        },
        (SplitViewDisplayMode::Overlay, false) => Frame {
            space: 0.0,
            content_dx: 0.0,
            pane_x: dir * o,
            visible: o,
            scrim: 0.0,
        },
        (SplitViewDisplayMode::CompactOverlay, true) => Frame {
            space: c,
            content_dx: 0.0,
            pane_x: 0.0,
            visible: o,
            scrim: 1.0,
        },
        (SplitViewDisplayMode::CompactOverlay, false) => Frame {
            space: c,
            content_dx: 0.0,
            pane_x: 0.0,
            visible: c,
            scrim: 0.0,
        },
        (SplitViewDisplayMode::Inline, true) | (SplitViewDisplayMode::CompactInline, true) => {
            Frame {
                space: o,
                content_dx: 0.0,
                pane_x: 0.0,
                visible: o,
                scrim: 0.0,
            }
        }
        (SplitViewDisplayMode::Inline, false) => Frame {
            space: 0.0,
            content_dx: 0.0,
            pane_x: dir * o,
            visible: o,
            scrim: 0.0,
        },
        (SplitViewDisplayMode::CompactInline, false) => Frame {
            space: c,
            content_dx: 0.0,
            pane_x: 0.0,
            visible: c,
            scrim: 0.0,
        },
    }
}

/// Whether the pane root is shown (not collapsed) in a settled state: open,
/// or closed in a mode with a compact rail.
fn shown_when(mode: SplitViewDisplayMode, open: bool) -> bool {
    open || mode.has_compact_rail()
}

/// The opening transition from a settled closed (or compact) state. Every
/// open storyboard starts from fixed keyframes, so an interruption jumps to
/// this start pose, as WinUI's discrete keyframes do.
fn open_tween(
    mode: SplitViewDisplayMode,
    o: f32,
    c: f32,
    placement: SplitViewPanePlacement,
) -> Tween {
    let dir = placement.dir();
    let (from, ms, curve) = match mode {
        SplitViewDisplayMode::Overlay => (
            rest_frame(mode, false, o, c, placement),
            OVERLAY_OPEN_MS,
            OVERLAY_CURVE,
        ),
        SplitViewDisplayMode::CompactOverlay => (
            rest_frame(mode, false, o, c, placement),
            OVERLAY_OPEN_MS,
            OVERLAY_CURVE,
        ),
        // Closed -> OpenInline: the pane slides in from the edge, the content
        // from its closed (full-width) place; the clip grows from nothing.
        SplitViewDisplayMode::Inline => (
            Frame {
                space: o,
                content_dx: dir * o,
                pane_x: dir * o,
                visible: 0.0,
                scrim: 0.0,
            },
            INLINE_OPEN_MS,
            INLINE_CURVE,
        ),
        // ClosedCompact -> OpenInline: the clip grows from the rail and the
        // content slides over by the open length minus the compact length.
        SplitViewDisplayMode::CompactInline => (
            Frame {
                space: o,
                content_dx: dir * (o - c),
                pane_x: 0.0,
                visible: c,
                scrim: 0.0,
            },
            INLINE_OPEN_MS,
            INLINE_CURVE,
        ),
    };
    Tween {
        from,
        to: rest_frame(mode, true, o, c, placement),
        ms,
        curve,
        shown_at_start: true,
        shown_at_end: true,
        scrim_live_at_start: mode.is_light_dismissible(),
        scrim_live_at_end: mode.is_light_dismissible(),
    }
}

/// The closing transition from the live pose `live`. Close storyboards
/// animate transforms from their current value and reset the discrete
/// channels at time zero (the scrim jumps to 1, the compact overlay clip
/// opens to the full pane, content snaps to its closed layout).
fn close_tween(
    mode: SplitViewDisplayMode,
    o: f32,
    c: f32,
    placement: SplitViewPanePlacement,
    live: Frame,
) -> Tween {
    let dir = placement.dir();
    match mode {
        SplitViewDisplayMode::Overlay => Tween {
            from: Frame {
                space: 0.0,
                content_dx: 0.0,
                pane_x: live.pane_x,
                visible: o,
                scrim: 1.0,
            },
            to: rest_frame(mode, false, o, c, placement),
            ms: OVERLAY_CLOSE_MS,
            curve: OVERLAY_CURVE,
            shown_at_start: true,
            shown_at_end: false,
            scrim_live_at_start: true,
            scrim_live_at_end: false,
        },
        SplitViewDisplayMode::CompactOverlay => Tween {
            from: Frame {
                space: c,
                content_dx: 0.0,
                pane_x: 0.0,
                visible: o,
                scrim: 1.0,
            },
            to: rest_frame(mode, false, o, c, placement),
            ms: OVERLAY_CLOSE_MS,
            curve: OVERLAY_CURVE,
            shown_at_start: true,
            shown_at_end: true,
            scrim_live_at_start: true,
            scrim_live_at_end: false,
        },
        SplitViewDisplayMode::Inline => {
            // OpenInline -> Closed: the content returns to the full-width
            // slot from the +O (left) / -O (right) keyframe; the pane slides
            // out and its clip shrinks from the open width. WinUI's right
            // placement clips to -O, which for the pane's outer-edge clip is
            // the same as the full pane sliding out behind the edge.
            let visible = match placement {
                SplitViewPanePlacement::Left => c,
                SplitViewPanePlacement::Right => o,
            };
            Tween {
                from: Frame {
                    space: 0.0,
                    content_dx: -dir * o,
                    pane_x: live.pane_x,
                    visible: live.visible,
                    scrim: 0.0,
                },
                to: Frame {
                    space: 0.0,
                    content_dx: 0.0,
                    pane_x: dir * o,
                    visible,
                    scrim: 0.0,
                },
                ms: INLINE_CLOSE_MS,
                curve: INLINE_CURVE,
                shown_at_start: true,
                shown_at_end: false,
                scrim_live_at_start: false,
                scrim_live_at_end: false,
            }
        }
        SplitViewDisplayMode::CompactInline => Tween {
            from: Frame {
                space: c,
                content_dx: -dir * (o - c),
                pane_x: 0.0,
                visible: o,
                scrim: 0.0,
            },
            to: rest_frame(mode, false, o, c, placement),
            // The template is asymmetric here: OpenInlineLeft ->
            // ClosedCompactLeft uses SplitViewPaneAnimationOpenDuration (0.2 s)
            // while OpenInlineRight -> ClosedCompactRight uses
            // SplitViewPaneAnimationCloseDuration (0.1 s).
            ms: match placement {
                SplitViewPanePlacement::Left => INLINE_OPEN_MS,
                SplitViewPanePlacement::Right => INLINE_CLOSE_MS,
            },
            curve: INLINE_CURVE,
            shown_at_start: true,
            shown_at_end: true,
            scrim_live_at_start: false,
            scrim_live_at_end: false,
        },
    }
}

/// The channels' live values and the per-frame task that drives them.
#[derive(Clone, Copy)]
struct Motion {
    frame: Signal<Frame>,
    shown: Signal<bool>,
    /// Whether the light-dismiss layer is alive (shown and hit-testable):
    /// true while a light-dismissible pane is open or closing.
    scrim_live: Signal<bool>,
    /// Whether a close transition is running: the high-contrast pane border
    /// stays visible until the close state applies, as in the storyboards.
    closing: Signal<bool>,
    task: Stored<Option<Spawned<()>>>,
    generation: Signal<u64>,
    owner: Owner,
}

impl Motion {
    fn new(frame: Frame, shown: bool, scrim_live: bool) -> Self {
        Self {
            frame: signal(frame),
            shown: signal(shown),
            scrim_live: signal(scrim_live),
            closing: signal(false),
            task: stored(None),
            generation: signal(0),
            owner: Owner::current(),
        }
    }

    fn bump(&self) -> u64 {
        let id = self.generation.get_untracked().wrapping_add(1);
        self.generation.set(id);
        id
    }

    fn cancel(&self) {
        if let Some(task) = self.task.replace(None) {
            task.cancel();
        }
        self.bump();
    }

    /// Cuts to a settled pose, stopping any running transition.
    fn snap(&self, frame: Frame, shown: bool, scrim_live: bool) {
        self.cancel();
        self.frame.set(frame);
        self.shown.set(shown);
        self.scrim_live.set(scrim_live);
        self.closing.set(false);
    }

    /// Starts `tween`, replacing any running transition and settling it at
    /// `now` on each frame delivered by the runtime.
    fn start(&self, tween: Tween, closing: bool) {
        self.cancel();
        let id = self.bump();
        self.frame.set(tween.from);
        // The open transitions set `PaneRoot.Visibility`, `HCPaneBorder` and
        // `LightDismissLayer` to `Visible` at 0:0:0; the close transitions keep
        // them and collapse or hide the layer only at their end.
        if tween.shown_at_start {
            self.shown.set(true);
        }
        if tween.scrim_live_at_start {
            self.scrim_live.set(true);
        }
        self.closing.set(closing);
        if tween.ms <= 0.0 {
            self.frame.set(tween.to);
            self.shown.set(tween.shown_at_end);
            self.scrim_live.set(tween.scrim_live_at_end);
            self.closing.set(false);
            return;
        }
        let motion = *self;
        let task = self.owner.run(|| {
            spawn(async move {
                let start = next_frame().await;
                loop {
                    let now = next_frame().await;
                    if motion.generation.get_untracked() != id {
                        break;
                    }
                    let elapsed = (now - start).as_secs_f32() * 1_000.0;
                    if elapsed >= tween.ms {
                        motion.frame.set(tween.to);
                        motion.shown.set(tween.shown_at_end);
                        motion.scrim_live.set(tween.scrim_live_at_end);
                        motion.closing.set(false);
                        break;
                    }
                    motion.frame.set(tween.at(elapsed));
                }
            })
        });
        self.task.replace(Some(task));
    }
}

/// The state an effect last saw, for telling an open change from a geometry
/// change.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    open: bool,
    mode: SplitViewDisplayMode,
    placement: SplitViewPanePlacement,
    open_length: f32,
    compact_length: f32,
}

fn sanitize_length(length: f32) -> f32 {
    if length.is_finite() && length > 0.0 {
        length
    } else {
        0.0
    }
}

fn sanitize_edges(edges: Edges<f32>) -> Edges<f32> {
    edges.map(|value| sanitize_length(*value))
}

fn sanitize_corners(corners: Corners<f32>) -> Corners<f32> {
    corners.map(|value| sanitize_length(*value))
}

fn pane_background(palette: Palette, custom: Option<AdaptiveColor>) -> AdaptiveColor {
    match custom {
        Some(color) => color,
        None if palette.high_contrast => palette.canvas,
        None => PANE_BACKGROUND,
    }
}

fn border_brush(palette: Palette, custom: Option<AdaptiveColor>) -> AdaptiveColor {
    match custom {
        Some(color) => color,
        None if palette.high_contrast => palette.ink,
        None => AdaptiveColor::TRANSPARENT,
    }
}

/// `HCPaneBorder`'s fill: `SystemControlForegroundTransparentBrush`,
/// transparent except for the window text color in high contrast.
fn hc_border_fill(palette: Palette) -> AdaptiveColor {
    if palette.high_contrast {
        palette.ink
    } else {
        AdaptiveColor::TRANSPARENT
    }
}

/// `SplitViewLightDismissOverlayBackground` for the overlay mode: visible only
/// with `On` (`Auto` shows none on desktop, and `Off` never does).
fn overlay_fill(palette: Palette, mode: LightDismissOverlayMode) -> AdaptiveColor {
    match mode {
        LightDismissOverlayMode::On => {
            if palette.high_contrast {
                let tint = |color: Hsla| Hsla {
                    a: SCRIM_ALPHA,
                    ..color
                };
                AdaptiveColor {
                    light: tint(palette.canvas.light),
                    dark: tint(palette.canvas.dark),
                }
            } else {
                AdaptiveColor::new(veil(SCRIM_ALPHA), shade(SCRIM_ALPHA))
            }
        }
        LightDismissOverlayMode::Auto | LightDismissOverlayMode::Off => AdaptiveColor::TRANSPARENT,
    }
}

/// The pane background's `BrushTransition` duration in milliseconds, or 0 for
/// an immediate change. `None` disables the transition, `NaN` disables it for
/// that value, and the rest clamps to Windows Composition's 1 ms to 24 days.
fn transition_duration_ms(
    target: AdaptiveColor,
    transition: Option<BrushTransition>,
    reduced_motion: bool,
) -> f32 {
    if reduced_motion || (target.light.a <= 0.0 && target.dark.a <= 0.0) {
        return 0.0;
    }
    let Some(transition) = transition else {
        return 0.0;
    };
    let duration = transition.duration.get();
    if duration.is_nan() {
        0.0
    } else {
        duration.clamp(1.0, MAX_TRANSITION_MS)
    }
}

thread_local! {
    /// The Escape transition a light-dismissible SplitView took, and which
    /// instance took it. NSH delivers a key to the focused view and every
    /// enabled ancestor in one pass (`Core::key_path`), so the outer pane of
    /// a nested SplitView hears the Escape the inner pane closed on. As
    /// WinUI's routed `KeyDown` marks the event handled before it tries to
    /// close, the innermost pane that can light dismiss claims the
    /// transition and the outer panes leave it alone.
    static ESCAPE_TAKEN: RefCell<Option<TakenEscape>> = const { RefCell::new(None) };
}

/// One SplitView's claim on an Escape transition.
#[derive(Clone)]
struct TakenEscape {
    event: KeyEvent,
    instance: u64,
}

/// Names each SplitView instance in [`ESCAPE_TAKEN`].
static NEXT_SPLIT_VIEW: AtomicU64 = AtomicU64::new(1);

/// Whether `instance` should leave this Escape alone because a SplitView
/// inside it, later on the same key path, already took it. A claim from
/// another press is dropped.
fn escape_taken_by_inner(instance: u64, event: &KeyEvent) -> bool {
    ESCAPE_TAKEN.with(|slot| {
        let mut slot = slot.borrow_mut();
        match slot.as_ref() {
            Some(taken) if taken.event != *event => {
                *slot = None;
                false
            }
            Some(taken) => taken.instance != instance,
            None => false,
        }
    })
}

/// Drops `instance`'s claim on `event`, when it still holds it: a pane that
/// can no longer light dismiss does not take Escape, so an outer SplitView
/// must hear it.
fn release_escape(instance: u64, event: &KeyEvent) {
    ESCAPE_TAKEN.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot
            .as_ref()
            .is_some_and(|taken| taken.instance == instance && taken.event == *event)
        {
            *slot = None;
        }
    });
}

/// Marks `event` handled by `instance` before the close is attempted, as
/// `CSplitView::OnKeyDown` sets `m_bHandled` before
/// `TryCloseLightDismissiblePane`.
fn take_escape(instance: u64, event: &KeyEvent) {
    ESCAPE_TAKEN.with(|slot| {
        *slot.borrow_mut() = Some(TakenEscape {
            event: event.clone(),
            instance,
        });
    });
    // The claim covers the turn this event reaches the views in. A commit
    // round ends it, so a later press that happens to carry an equal
    // `KeyEvent` (synthetic input, a test) starts unclaimed.
    after_render(|| {
        ESCAPE_TAKEN.with(|slot| *slot.borrow_mut() = None);
    });
}

/// WinUI's `SplitView` with a controlled `IsPaneOpen`.
///
/// `is_pane_open` is the value shown; requests to change it (the
/// light-dismiss scrim or Escape) call `change` with the next value and the
/// caller owns the value. `pane` is arranged against the placed edge and
/// `content` fills the rest; both stay mounted while the pane is closed, so
/// their state survives a close.
///
/// The pane slides and clips with WinUI's storyboards: 350 ms/120 ms overlay
/// curves, 200 ms/100 ms inline curves (`0.1,0.9 0.2,1.0` and
/// `0.0,0.35 0.15,1.0`), and reduced motion cuts to each settled pose. In
/// `Overlay` and `CompactOverlay` the pane is light-dismissible: a press on
/// the scrim, Escape, or a size change of the SplitView requests a close
/// through `change(false)`, and focus moves to the pane root on open and back
/// to [`SplitViewSettings::focus_return`] on close.
pub fn fluent_split_view(
    is_pane_open: impl Into<Prop<bool>>,
    settings: SplitViewSettings,
    change: impl Fn(bool) + 'static,
    pane: impl IntoElement,
    content: impl IntoElement,
) -> View {
    fluent_split_view_with_events(
        is_pane_open,
        settings,
        change,
        SplitViewEvents::default(),
        pane,
        content,
    )
}

/// [`fluent_split_view`] with [`SplitViewEvents`].
pub fn fluent_split_view_with_events(
    is_pane_open: impl Into<Prop<bool>>,
    settings: SplitViewSettings,
    change: impl Fn(bool) + 'static,
    events: SplitViewEvents,
    pane: impl IntoElement,
    content: impl IntoElement,
) -> View {
    let theme = FluentTheme::current();
    let palette = theme.palette;
    let is_open: Prop<bool> = is_pane_open.into();
    let change: Rc<dyn Fn(bool)> = Rc::new(change);

    let placement_right = move || settings.pane_placement.get() == SplitViewPanePlacement::Right;
    let dismissible = move || settings.display_mode.get().is_light_dismissible();

    // `OpenPaneLength="Auto"` (NaN) is the pane root's measured width; a
    // fixed length is sanitized to a non-negative finite value.
    let measured = signal(0.0_f32);
    let auto_width = move || settings.open_pane_length.get().is_nan();
    let open_length = computed(move || {
        let raw = settings.open_pane_length.get();
        if raw.is_nan() {
            measured.get().max(0.0)
        } else {
            sanitize_length(raw)
        }
    });
    let compact_length = computed(move || {
        let raw = settings.compact_pane_length.get();
        sanitize_length(raw).min(open_length.get())
    });

    let initial_open = is_open.get_untracked();
    let initial_mode = settings.display_mode.get_untracked();
    let initial_placement = settings.pane_placement.get_untracked();
    let initial_open_length = open_length.get_untracked();
    let initial_compact_length = compact_length.get_untracked();
    let initial_frame = rest_frame(
        initial_mode,
        initial_open,
        initial_open_length,
        initial_compact_length,
        initial_placement,
    );
    let motion = Motion::new(
        initial_frame,
        shown_when(initial_mode, initial_open),
        initial_mode.is_light_dismissible() && initial_open,
    );
    let state = stored(Seen {
        open: initial_open,
        mode: initial_mode,
        placement: initial_placement,
        open_length: initial_open_length,
        compact_length: initial_compact_length,
    });
    let dismissing = signal(false);
    let took_focus = signal(false);

    let pane_ref = element_ref();
    let root_ref = element_ref();

    let restore_focus = move || {
        if !took_focus.get_untracked() {
            return;
        }
        took_focus.set(false);
        match settings.focus_return.get_untracked() {
            Some(target) => target.focus_back(pane_ref),
            None => pane_ref.blur(),
        }
    };

    // Light dismiss: the scrim, Escape, and a size change close a
    // light-dismissible pane through `change(false)` unless `PaneClosing`
    // cancels it. `dismissing` blocks a second request before the close
    // lands and tells the effect that `PaneClosing` already ran.
    let request_dismiss: Rc<dyn Fn()> = {
        let change = Rc::clone(&change);
        let events = events.clone();
        Rc::new(move || {
            if !settings.display_mode.get_untracked().is_light_dismissible()
                || !is_open.get_untracked()
                || dismissing.get_untracked()
            {
                return;
            }
            if let Some(closing) = &events.pane_closing
                && closing()
            {
                return;
            }
            dismissing.set(true);
            change(false);
            // If the app kept the pane open, let the next request through.
            after_render(move || {
                if is_open.get_untracked() {
                    dismissing.set(false);
                }
            });
        })
    };

    // Opening, closing, and geometry-only changes (display mode, placement,
    // lengths). The thumb has no geometry of its own: it follows the value.
    {
        let events = events.clone();
        let restore = restore_focus;
        effect(move || {
            let open = is_open.get();
            let mode = settings.display_mode.get();
            let placement = settings.pane_placement.get();
            let o = open_length.get();
            let c = compact_length.get();
            let previous = state.get();
            let mode_changed = previous.mode != mode || previous.placement != placement;
            let geometry_changed = mode_changed
                || (previous.open_length - o).abs() > 0.01
                || (previous.compact_length - c).abs() > 0.01;
            if previous.open == open && !geometry_changed {
                return;
            }
            state.replace(Seen {
                open,
                mode,
                placement,
                open_length: o,
                compact_length: c,
            });
            let reduced = untracked(|| theme.reduced_motion());
            let settled = rest_frame(mode, open, o, c, placement);
            let settled_shown = shown_when(mode, open);
            let settled_scrim_live = mode.is_light_dismissible() && open;
            if previous.open == open {
                // Geometry changed with the same open state: WinUI calls
                // UpdateVisualState(false), cutting to the settled pose, and a
                // DisplayMode change restores the saved focus.
                if previous.mode != mode || previous.placement != placement {
                    restore();
                }
                motion.snap(settled, settled_shown, settled_scrim_live);
                return;
            }
            let by_light_dismiss = dismissing.get_untracked();
            if by_light_dismiss {
                dismissing.set(false);
            }
            if open {
                if let Some(listener) = &events.pane_opening {
                    listener();
                }
                if mode.is_light_dismissible() {
                    took_focus.set(true);
                    if let Some(target) = settings.focus_return.get_untracked() {
                        target.focus_back_origin();
                    }
                    after_render(move || pane_ref.focus());
                } else {
                    took_focus.set(false);
                }
                if let Some(listener) = &events.pane_opened {
                    listener();
                }
                if reduced {
                    motion.snap(settled, settled_shown, settled_scrim_live);
                } else {
                    motion.start(open_tween(mode, o, c, placement), false);
                }
            } else {
                if !by_light_dismiss && let Some(closing) = &events.pane_closing {
                    // Closing because the app changed IsPaneOpen is not
                    // cancelable, as in WinUI.
                    let _ = closing();
                }
                if mode.is_light_dismissible() {
                    restore();
                }
                if let Some(listener) = &events.pane_closed {
                    listener();
                }
                if reduced {
                    motion.snap(settled, settled_shown, settled_scrim_live);
                } else {
                    let live = motion.frame.get_untracked();
                    motion.start(close_tween(mode, o, c, placement, live), true);
                }
            }
        });
    }

    // The pane root's width: fixed when OpenPaneLength is a number, natural
    // (shrink-wrapped around its content) for Auto.
    let pane_inner = view()
        .grid()
        .h_full()
        .style_when(move || !auto_width(), |style| style.w_full())
        .child(pane);

    let hc_border = view()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .w(px(1.0))
        .style_with(move |style| {
            if placement_right() {
                style.left(px(0.0))
            } else {
                style.right(px(0.0))
            }
        })
        .bg(move || hc_border_fill(palette))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .style_when(
            move || !(is_open.get() || motion.closing.get()),
            |style| style.invisible(),
        );

    let pane_root = view()
        .grid()
        .absolute()
        .top(px(0.0))
        .bottom(px(0.0))
        .style_with(move |style| {
            let style = if placement_right() {
                style.right(px(0.0))
            } else {
                style.left(px(0.0))
            };
            if auto_width() {
                style
            } else {
                style.w(px(open_length.get()))
            }
        })
        .z_index(1)
        .overflow_hidden()
        .translate_x(move || px(motion.frame.get().pane_x))
        .clip_path(move || {
            let hidden = (open_length.get() - motion.frame.get().visible).max(0.0);
            if placement_right() {
                ClipInset::new().left(px(hidden))
            } else {
                ClipInset::new().right(px(hidden))
            }
        })
        .bg(move || pane_background(palette, settings.pane_background.get()))
        .transition_colors()
        .duration(move || {
            transition_duration_ms(
                pane_background(palette, settings.pane_background.get()),
                settings.pane_background_transition.get(),
                theme.reduced_motion(),
            )
        })
        .ease_linear()
        .border_color(move || border_brush(palette, settings.border_brush.get()))
        .border_t(move || px(sanitize_edges(settings.border_thickness.get()).top))
        .border_r(move || px(sanitize_edges(settings.border_thickness.get()).right))
        .border_b(move || px(sanitize_edges(settings.border_thickness.get()).bottom))
        .border_l(move || px(sanitize_edges(settings.border_thickness.get()).left))
        .rounded_tl(move || px(sanitize_corners(settings.corner_radius.get()).top_left))
        .rounded_tr(move || px(sanitize_corners(settings.corner_radius.get()).top_right))
        .rounded_br(move || px(sanitize_corners(settings.corner_radius.get()).bottom_right))
        .rounded_bl(move || px(sanitize_corners(settings.corner_radius.get()).bottom_left))
        .pointer_events(move || {
            if motion.shown.get() {
                PointerEvents::Auto
            } else {
                PointerEvents::None
            }
        })
        .accessibility_elements_hidden(move || !motion.shown.get())
        .style_when(move || !motion.shown.get(), |style| style.invisible())
        .focusable(move || dismissible() && is_open.get() && motion.shown.get())
        .element_ref(&pane_ref)
        .child(pane_inner)
        .child(hc_border);

    let damp = {
        let request = Rc::clone(&request_dismiss);
        move || request()
    };
    let scrim = view()
        .absolute()
        .inset_0()
        .bg(move || overlay_fill(palette, settings.light_dismiss_overlay.get()))
        .opacity(move || motion.frame.get().scrim)
        .pointer_events(move || {
            if motion.scrim_live.get() {
                PointerEvents::Auto
            } else {
                PointerEvents::None
            }
        })
        .accessibility_elements_hidden(true)
        .focusable(false)
        .on_press(damp);

    let content_wrap = view()
        .grid()
        .relative()
        .w_full()
        .h_full()
        .translate_x(move || px(motion.frame.get().content_dx))
        .child(content);

    let content_area = view()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .style_with(move |style| {
            let space = motion.frame.get().space;
            if placement_right() {
                style.pr(px(space))
            } else {
                style.pl(px(space))
            }
        })
        .child(content_wrap)
        .child(scrim);

    // Measure the pane root for OpenPaneLength="Auto" and watch the
    // SplitView's own size: a size change after the first layout light-
    // dismisses, as WinUI's SizeChanged does (it ignores the initial size).
    watch_measure(
        move || pane_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            let width = measurement.frame.size.width.0;
            if (measured.get_untracked() - width).abs() > 0.05 {
                measured.set(width);
            }
        },
    );
    let last_size = stored((0.0_f32, 0.0_f32));
    {
        let request = Rc::clone(&request_dismiss);
        watch_measure(
            move || root_ref.node(),
            move |measurement: &Measurement, _root: Size<Points>| {
                let width = measurement.frame.size.width.0;
                let height = measurement.frame.size.height.0;
                let (prev_width, prev_height) = last_size.replace((width, height));
                if (prev_width != 0.0 || prev_height != 0.0)
                    && (prev_width != width || prev_height != height)
                    && settings.display_mode.get_untracked().is_light_dismissible()
                    && is_open.get_untracked()
                {
                    request();
                }
            },
        );
    }

    let instance = NEXT_SPLIT_VIEW.fetch_add(1, Ordering::Relaxed);
    let key_dismiss = {
        let request = Rc::clone(&request_dismiss);
        move |event: &KeyEvent| {
            let can_light_dismiss = settings.display_mode.get_untracked().is_light_dismissible()
                && is_open.get_untracked()
                && !dismissing.get_untracked();
            if !can_light_dismiss {
                release_escape(instance, event);
                return;
            }
            if escape_taken_by_inner(instance, event) {
                return;
            }
            take_escape(instance, event);
            request();
        }
    };
    view()
        .relative()
        .flex_col()
        .w_full()
        .h_full()
        .overflow_hidden()
        .element_ref(&root_ref)
        .capture_keys(move || {
            if dismissible() && is_open.get() {
                KeyCapture::keys([Keystroke {
                    modifiers: Modifiers::default(),
                    key: Key::Escape,
                }])
            } else {
                KeyCapture::None
            }
        })
        .on_key_down(move |event: &KeyEvent| {
            if event.repeat || !event.default_prevented || event.key.as_ref() != "Escape" {
                return;
            }
            key_dismiss(event);
        })
        .child(content_area)
        .child(pane_root)
}
