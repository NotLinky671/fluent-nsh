//! WinUI's `Slider`: the 32 DIP band that holds a 4 DIP rail, the accent fill
//! from the rail's start to the thumb, the optional tick bars and the 18 DIP
//! thumb whose 12 DIP dot grows while the pointer is on it. The sizes and the
//! state colours come from `Slider_themeresources.xaml`; the travel, the
//! clicking and stepping maths are based on `Slider_Partial.cpp`. Tick snapping
//! is explicitly anchored to the ordered minimum, just like our tick bars.
//!
//! WinUI keeps three things a plain range input does not: the thumb travels
//! `track - thumb` so it stays inside the track at both ends, a press on the
//! track jumps the value to the pointer before the drag continues, and
//! `SnapsTo` picks whether the value follows `StepFrequency` or
//! `TickFrequency`. All three decide the value here, so the control is drawn
//! from scratch rather than wrapping NSH's slider.

use std::rc::Rc;

use nsh_core::element::after_render;
use nsh_core::keymap::{Key, Keystroke, Modifiers};
use nsh_core::prelude::*;
use nsh_core::{AccessibilityActionDef, AccessibilityValue, KeyCapture, TouchEvent, TouchPhase};

use super::interaction::focus;
use crate::theme::{FluentTheme, Palette, edge, shade, veil};

/// `SliderTrackThemeHeight`: the rail's thickness.
const TRACK_THICKNESS: f32 = 4.0;
/// `SliderTrackCornerRadius`: half the rail's thickness.
const TRACK_RADIUS: f32 = 2.0;
/// `SliderPreContentMargin` and `SliderPostContentMargin`: the 14 DIP the
/// template reserves before and after the rail for the outside tick bars.
const CONTENT_MARGIN: f32 = 14.0;
/// `SliderHorizontalHeight` and `SliderVerticalWidth`: the band the rail, the
/// ticks and the thumb share.
const HORIZONTAL_HEIGHT: f32 = 32.0;
const VERTICAL_WIDTH: f32 = 32.0;
/// `SliderHorizontalThumbWidth` and `…ThumbHeight`: the thumb's box.
const THUMB_SIZE: f32 = 18.0;
/// `SliderInnerThumbWidth` and `…Height`: the accent dot inside the thumb.
const INNER_SIZE: f32 = 12.0;
const INNER_INSET: f32 = (THUMB_SIZE - INNER_SIZE) / 2.0;
/// The thumb's template says `Margin="-2"`: its background and border paint a
/// 22 DIP circle around the 18 DIP box.
const THUMB_OVERHANG: f32 = 2.0;
const THUMB_PAINT: f32 = THUMB_SIZE + THUMB_OVERHANG * 2.0;
/// `SliderThumbCornerRadius`, on the painted 22 DIP box.
const THUMB_RADIUS: f32 = 10.0;
/// `BorderThickness="1"` of `SliderThumbBorderBrush`.
const THUMB_STROKE: f32 = 1.0;
/// `SliderTopHeaderMargin`'s bottom edge (0,0,0,4).
const HEADER_GAP: f32 = 4.0;
/// A `TickBar` mark: 1 DIP across the bar, 4 DIP along it.
const TICK_THICKNESS: f32 = 1.0;
const TICK_LENGTH: f32 = 4.0;
/// `Margin="0,0,0,4"`: the gap between a tick bar and the rail.
const TICK_GAP: f32 = 4.0;
/// `VerticalAlignment="Bottom"` on the leading bar: 4 DIP of margin, the 4 DIP
/// bar, then the 4 DIP gap and the rail start at the band's 14 DIP.
const TICK_START: f32 = CONTENT_MARGIN - TICK_GAP - TICK_LENGTH;
/// `Margin="0,4,0,0"` on the trailing bar, past the rail's 4 DIP.
const TICK_END: f32 = CONTENT_MARGIN + TRACK_THICKNESS + TICK_GAP;
/// `CommonStates` scales `SliderInnerThumb` from its 12 DIP: 0.86 is the
/// template's "14px to 12px", 1.167 grows it to 14 and 0.71 shrinks it to 10.
const DOT_REST_SCALE: f32 = 0.86;
const DOT_HOVER_SCALE: f32 = 1.167;
const DOT_PRESSED_SCALE: f32 = 0.71;
/// `ControlFastAnimationDuration` (the resting and disabled dot) and
/// `ControlNormalAnimationDuration` (hover and press).
const FAST_MS: f32 = 83.0;
const NORMAL_MS: f32 = 167.0;
/// `TickFrequency` divides the range; a tiny one must not flood the scene.
const MAX_TICKS: i64 = 512;
/// Values closer than this are the same value: snapping adds float noise.
const SAME_VALUE: f64 = 1e-9;

/// `ControlStrongFillColorDefault` (`SliderTrackFill`): #72000000 / #8BFFFFFF.
const TRACK_FILL: AdaptiveColor = edge(shade(114.0 / 255.0), veil(139.0 / 255.0));
/// `ControlStrongFillColorDisabled` (`SliderTrackFillDisabled`).
const TRACK_FILL_DISABLED: AdaptiveColor = edge(shade(81.0 / 255.0), veil(63.0 / 255.0));
/// `ControlFillColorInputActive`: in light mode the inline bar is white on the
/// rail, in dark mode the opaque `#B31E1E1E` reads as `#1E1E1E`.
const INLINE_TICK_FILL: AdaptiveColor = AdaptiveColor::rgb(0xFFFFFF, 0x1E1E1E);
/// `ControlSolidFillColorDefault` (`SliderOuterThumbBackground`).
const THUMB_FILL: AdaptiveColor = AdaptiveColor::rgb(0xFFFFFF, 0x454545);
/// `ControlElevationBorderBrush` (`SliderThumbBorderBrush`): WinUI's 6% stroke,
/// a touch stronger where it meets the edge.
const THUMB_EDGE: AdaptiveColor = edge(shade(15.0 / 255.0), veil(24.0 / 255.0));
/// The thumb's top edge inside the band: `(32 - 18) / 2`.
const THUMB_TOP: f32 = (HORIZONTAL_HEIGHT - THUMB_SIZE) / 2.0;
/// `SetDefaultThumbToolTip`'s box: `SLIDER_TOOLTIP_DEFAULT_FONT_SIZE` and the
/// 8/3/8/5 padding it gives the tooltip.
const TOOLTIP_FONT: f32 = 15.0;
const TOOLTIP_PAD_X: f32 = 8.0;
const TOOLTIP_PAD_TOP: f32 = 3.0;
const TOOLTIP_PAD_BOTTOM: f32 = 5.0;
/// The tooltip's `ControlCornerRadius` and 1 DIP `ToolTipBorderThemeThickness`.
const TOOLTIP_RADIUS: f32 = 4.0;
const TOOLTIP_STROKE: f32 = 1.0;
/// The gap `ToolTipService` leaves between the thumb and the popup. WinUI
/// reads `DEFAULT_MOUSE_OFFSET` and inflates the thumb's rect by it before the
/// top/left placement (`ToolTip_Partial.h:11`, `ToolTip_Partial.cpp:1275`).
const TOOLTIP_POINTER_GAP: f32 = 20.0;
/// `DEFAULT_KEYBOARD_OFFSET` (`ToolTip_Partial.h:10`).
const TOOLTIP_KEYBOARD_GAP: f32 = 12.0;
/// The tooltip's elevation: `ApplyElevationEffect(contentPresenter)` gives it
/// `s_elevationBaseDepth` of Z translation (`ElevationHelper.cpp:19`), the
/// depth menus use. WinUI only lowers it to 16 under legacy drop shadows.
const TOOLTIP_SHADOW_DEPTH: f32 = 32.0;
/// `FadeInThemeAnimation`'s opening duration.
const TOOLTIP_FADE_MS: f32 = 167.0;

/// WinUI `Slider.Orientation`. Vertical sliders have their minimum at the
/// bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// WinUI `Slider.TickPlacement`: where the tick bars sit around the rail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderTickPlacement {
    #[default]
    None,
    TopLeft,
    BottomRight,
    Outside,
    Inline,
}

/// WinUI `SliderSnapsTo`: what the value lands on while the pointer or the
/// keyboard moves it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderSnapTo {
    #[default]
    /// Snap pointer input to multiples of the step measured from zero.
    StepValues,
    /// Snap from the ordered minimum, keeping a short final interval reachable.
    /// Invalid tick frequencies fall back to `StepValues`.
    Ticks,
}

/// WinUI `Slider`'s properties beyond the value and its header.
///
/// Every field is a [`Prop`], so a caller can drive `Minimum`, `Maximum` or
/// `StepFrequency` from a signal and the slider follows, as the options of
/// WinUI Gallery's "Range and steps" and "Tick marks" examples do.
#[derive(Clone, Copy, Debug)]
pub struct SliderSettings {
    /// `Minimum`.
    pub min: Prop<f64>,
    /// `Maximum`.
    pub max: Prop<f64>,
    /// `StepFrequency`: the step the value snaps to while `snaps_to` is
    /// [`SliderSnapTo::StepValues`].
    pub step: Prop<f64>,
    /// `SmallChange`: what the keyboard's arrows move by. Zero, WinUI's
    /// default in practice, follows `step`.
    pub small_change: Prop<f64>,
    /// `TickFrequency`: the spacing of the tick marks. Zero draws none.
    pub tick_frequency: Prop<f64>,
    /// `TickPlacement`.
    pub tick_placement: Prop<SliderTickPlacement>,
    /// `SnapsTo`.
    pub snaps_to: Prop<SliderSnapTo>,
    /// `Orientation`. Read once, when the slider is made: an orientation is
    /// part of the layout, not of a value.
    pub orientation: Prop<SliderOrientation>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
}

impl Default for SliderSettings {
    fn default() -> Self {
        Self {
            min: Prop::from(0.0),
            max: Prop::from(100.0),
            step: Prop::from(1.0),
            small_change: Prop::from(0.0),
            tick_frequency: Prop::from(0.0),
            tick_placement: Prop::from(SliderTickPlacement::None),
            snaps_to: Prop::from(SliderSnapTo::StepValues),
            orientation: Prop::from(SliderOrientation::Horizontal),
            disabled: Prop::from(false),
        }
    }
}

impl SliderSettings {
    /// WinUI's defaults: 0 to 100 by 1, no ticks, horizontal, enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Minimum`.
    pub fn min(mut self, min: impl Into<Prop<f64>>) -> Self {
        self.min = min.into();
        self
    }

    /// `Maximum`.
    pub fn max(mut self, max: impl Into<Prop<f64>>) -> Self {
        self.max = max.into();
        self
    }

    /// `Minimum` and `Maximum` together.
    pub fn range(self, min: impl Into<Prop<f64>>, max: impl Into<Prop<f64>>) -> Self {
        self.min(min).max(max)
    }

    /// `StepFrequency`.
    pub fn step(mut self, step: impl Into<Prop<f64>>) -> Self {
        self.step = step.into();
        self
    }

    /// `SmallChange`: what the keyboard's arrows move by.
    pub fn small_change(mut self, small_change: impl Into<Prop<f64>>) -> Self {
        self.small_change = small_change.into();
        self
    }

    /// `TickFrequency` and `TickPlacement`.
    pub fn tick_marks(
        mut self,
        frequency: impl Into<Prop<f64>>,
        placement: impl Into<Prop<SliderTickPlacement>>,
    ) -> Self {
        self.tick_frequency = frequency.into();
        self.tick_placement = placement.into();
        self
    }

    /// `SnapsTo`.
    pub fn snaps_to(mut self, snaps_to: impl Into<Prop<SliderSnapTo>>) -> Self {
        self.snaps_to = snaps_to.into();
        self
    }

    /// `Orientation="Vertical"`.
    pub fn vertical(mut self) -> Self {
        self.orientation = Prop::from(SliderOrientation::Vertical);
        self
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

/// One press in progress, from the pointer's coordinate along the travel.
///
/// A press on the track jumps the value first, so `value` is what the pointer
/// already showed; the drag then adds the travel since `from`. WinUI measures
/// the drag the same way (`OnThumbDragDelta` scales the pointer's change).
#[derive(Clone, Copy)]
struct Drag {
    /// The pointer's coordinate on the travel axis, at the press.
    from: f32,
    /// The value the press already showed.
    value: f64,
    /// Whether the press landed on the thumb (which keeps its value) rather
    /// than on the track (which jumps).
    on_thumb: bool,
}

/// One frame's colours, from WinUI's `CommonStates`.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Paint {
    /// `SliderTrackFill`: the rail behind the value.
    rail: AdaptiveColor,
    /// `SliderTrackValueFill` and `SliderThumbBackground`: the fill the
    /// pointer moves and the dot inside the thumb share one accent token.
    accent: AdaptiveColor,
    /// `SliderTickBarFill`.
    tick: AdaptiveColor,
    /// `SliderInlineTickBarFill`: the inline bar is a fill inside the rail, so
    /// it reads as a gap in the accent run rather than a mark beside it.
    inline: AdaptiveColor,
    /// `SliderOuterThumbBackground`: `ControlSolidFillColorDefault`, the disc
    /// the accent dot sits in.
    thumb: AdaptiveColor,
    /// `SliderThumbBorderBrush`: `ControlElevationBorderBrush`, the disc's
    /// hairline.
    thumb_edge: AdaptiveColor,
    /// `ToolTipBackground`: `ControlSolidFillColorDefault`, the same fill as
    /// the disc, so the tooltip reads as the thumb's label.
    tooltip: AdaptiveColor,
    /// `ToolTipBorderBrush`: `ControlElevationBorderBrush`.
    tooltip_edge: AdaptiveColor,
}

/// The state's colours. WinUI's track keeps `ControlStrongFillColorDefault`
/// in every state but disabled; the accent fill and the dot step through
/// `AccentFillColorDefault`, `…Secondary`, `…Tertiary` and `…Disabled`.
fn paint(palette: Palette, disabled: bool, pressed: bool, hovered: bool) -> Paint {
    if palette.high_contrast {
        return Paint {
            rail: if disabled {
                palette.disabled_text
            } else {
                palette.ink
            },
            accent: if disabled {
                palette.disabled_text
            } else {
                palette.action
            },
            tick: if disabled {
                palette.disabled_text
            } else {
                palette.ink
            },
            thumb: palette.control_fill,
            thumb_edge: palette.ink,
            inline: palette.ink,
            tooltip: palette.control_fill,
            tooltip_edge: palette.ink,
        };
    }
    Paint {
        rail: if disabled {
            TRACK_FILL_DISABLED
        } else {
            TRACK_FILL
        },
        accent: if disabled {
            palette.accent_fill_disabled
        } else if pressed {
            palette.accent_fill_pressed
        } else if hovered {
            palette.accent_fill_hover
        } else {
            palette.accent_fill
        },
        tick: if disabled {
            TRACK_FILL_DISABLED
        } else {
            TRACK_FILL
        },
        inline: INLINE_TICK_FILL,
        thumb: THUMB_FILL,
        thumb_edge: THUMB_EDGE,
        tooltip: THUMB_FILL,
        tooltip_edge: THUMB_EDGE,
    }
}

/// `[min, max]` ordered, so a caller that swaps the two still gets a range.
fn span(min: f64, max: f64) -> (f64, f64) {
    if !min.is_finite() || !max.is_finite() || !(max - min).is_finite() {
        (0.0, 100.0)
    } else if min <= max {
        (min, max)
    } else {
        (max, min)
    }
}

fn bounded(value: f64, low: f64, high: f64) -> f64 {
    if value.is_nan() {
        low
    } else {
        value.clamp(low, high)
    }
}

/// Where `value` sits in the thumb's travel, from 0 at `min` to 1 at `max`.
fn fraction(value: f64, min: f64, max: f64) -> f32 {
    let (low, high) = span(min, max);
    if high <= low {
        return 0.0;
    }
    (((value - low) / (high - low)) as f32).clamp(0.0, 1.0)
}

/// The value at `fraction` of the thumb's travel.
fn value_at(fraction: f32, min: f64, max: f64) -> f64 {
    let (low, high) = span(min, max);
    low + f64::from(fraction) * (high - low)
}

/// WinUI's `GetClosestStep`: the `step` multiple, measured from zero, that
/// `from` is nearest, kept inside the range; a tie keeps the smaller one.
fn closest_step(step: f64, from: f64, min: f64, max: f64) -> f64 {
    let (low, high) = span(min, max);
    let from = bounded(from, low, high);
    let units = from / step;
    if !step.is_finite() || step <= 0.0 || !units.is_finite() {
        return from;
    }
    let next = (units.ceil() * step).clamp(low, high);
    let previous = (units.floor() * step).clamp(low, high);
    if (from - previous).abs() <= (next - from).abs() {
        previous
    } else {
        next
    }
}

/// Quotients such as 0.3 / 0.1 may fall just short of an integer. Use a
/// relative rounding tolerance, not the absolute change threshold in value units.
fn tick_units(value: f64, low: f64, frequency: f64) -> f64 {
    let units = (value - low) / frequency;
    let nearest = units.round();
    // Subtracting a large origin may lose more precision than division.
    if nearest.mul_add(frequency, low) == value
        || (units - nearest).abs() <= 8.0 * f64::EPSILON * units.abs()
    {
        nearest
    } else {
        units
    }
}

/// StepValues retains its zero-based pointer and keyboard grids. Valid Ticks
/// share a minimum-based grid with the marks, plus a reachable upper endpoint.
struct SnapGrid {
    low: f64,
    high: f64,
    step: f64,
    ticks: bool,
}

impl SnapGrid {
    fn new(min: f64, max: f64, mode: SliderSnapTo, step: f64, frequency: f64) -> Self {
        let (low, high) = span(min, max);
        let ticks = mode == SliderSnapTo::Ticks && frequency.is_finite() && frequency > 0.0;
        let step = if ticks {
            frequency
        } else if step.is_finite() && step > 0.0 {
            step
        } else {
            0.0
        };
        Self {
            low,
            high,
            step,
            ticks,
        }
    }

    fn tick(&self, index: f64) -> f64 {
        if index <= 0.0 {
            self.low
        } else if index >= tick_units(self.high, self.low, self.step) {
            self.high
        } else {
            index.mul_add(self.step, self.low)
        }
    }

    fn snap(&self, value: f64) -> f64 {
        if !self.ticks {
            return closest_step(self.step, value, self.low, self.high);
        }
        let value = bounded(value, self.low, self.high);
        let units = tick_units(value, self.low, self.step);
        if !units.is_finite() || value == self.high {
            return value;
        }
        let lower = self.tick(units.floor());
        let upper = self.tick(units.ceil());
        if value <= lower.midpoint(upper) {
            lower
        } else {
            upper
        }
    }

    fn nudge(&self, now: f64, direction: f64, page: bool, small: f64) -> f64 {
        let tenth = (self.high - self.low) / 10.0;
        if self.ticks {
            let units = tick_units(now, self.low, self.step);
            let count = if page {
                (tenth / self.step).round().max(1.0)
            } else {
                1.0
            };
            if !units.is_finite() || !count.is_finite() {
                let delta = if page { tenth } else { self.step };
                return self.snap(now + direction * delta);
            }
            // An off-grid value (including a short final interval) first moves
            // to the next tick in the requested direction. Pages count ticks,
            // not multiples of a second, coarser grid.
            return self.tick(if direction < 0.0 {
                units.ceil() - count
            } else {
                units.floor() + count
            });
        }
        let distance = if page {
            tenth
        } else if small.is_finite() && small > 0.0 {
            small
        } else if self.step > 0.0 {
            self.step
        } else {
            tenth
        };
        keyboard_step(now, direction, distance, self.low, self.high)
    }

    fn changed(&self, now: f64, next: f64) -> bool {
        // Tick proposals are canonical points. A short tail or an entire tick
        // can be smaller than the continuous slider's noise threshold.
        if self.ticks {
            now != next
        } else {
            (next - now).abs() > SAME_VALUE
        }
    }

    fn text(&self, value: f64) -> String {
        if !self.ticks {
            return format_value(value, self.step);
        }
        let decimals = step_decimals(self.step)
            .max(step_decimals(self.low.abs()))
            .max(step_decimals(self.high.abs()));
        format!("{value:.decimals$}")
    }
}

/// WinUI's `Step` uses the keyboard interval's own grid, not the pointer's.
fn keyboard_step(now: f64, direction: f64, distance: f64, low: f64, high: f64) -> f64 {
    if !distance.is_finite() || distance <= 0.0 {
        return now;
    }
    // The maximum may be the end of a shortened interval. Step back to the
    // last full grid point rather than skipping it.
    let units = high / distance;
    if direction < 0.0 && now == high && units.is_finite() && units.fract().abs() > SAME_VALUE {
        return bounded(units.floor() * distance, low, high);
    }
    closest_step(distance, now + direction * distance, low, high)
}

/// The axis offset measured from the screen's top or left, shared by the
/// thumb, its tooltip and each tick. `offset` is measured from the minimum.
fn axis_origin(travel: f32, offset: f32, vertical: bool) -> f32 {
    if vertical { travel - offset } else { offset }
}

/// The tick marks' ordinals: `0` at `min`, `TickFrequency` apart, the last one
/// at or below `max`, as `TickBar` fills its bar.
fn tick_ordinals(min: f64, max: f64, frequency: f64) -> Vec<u32> {
    let (low, high) = span(min, max);
    if !frequency.is_finite() || frequency <= 0.0 || high <= low {
        return Vec::new();
    }
    let count = tick_units(high, low, frequency).floor();
    if !count.is_finite() || count < 0.0 {
        return Vec::new();
    }
    let count = count.min((MAX_TICKS - 1) as f64) as u32;
    (0..=count).collect()
}

/// Where the `ordinal`th tick sits on its bar, from 0 to 1.
fn tick_fraction(ordinal: u32, min: f64, max: f64, frequency: f64) -> f32 {
    let (low, high) = span(min, max);
    fraction(f64::from(ordinal).mul_add(frequency, low), low, high)
}

/// The decimals `Slider_Partial.cpp`'s tooltip gives a step, at most four.
fn step_decimals(step: f64) -> usize {
    if !step.is_finite() || step <= 0.0 {
        return 0;
    }
    let mut scale = 1.0;
    for places in 0..=4 {
        let scaled = step * scale;
        if (scaled.round() - scaled).abs() < 1e-9 {
            return places;
        }
        scale *= 10.0;
    }
    4
}

/// The value as automation reads it, with the step's own decimals.
fn format_value(value: f64, step: f64) -> String {
    let decimals = step_decimals(step);
    format!("{value:.decimals$}")
}

/// Which tick bars the placement shows.
#[derive(Clone, Copy, PartialEq)]
enum TickSide {
    /// `TopTickBar` or `LeftTickBar`.
    Start,
    /// `BottomTickBar` or `RightTickBar`.
    End,
    /// `HorizontalInlineTickBar` or `VerticalInlineTickBar`.
    Inline,
}

impl TickSide {
    /// The DIP offset from the band's start, for the bar's own axis: the
    /// template bottom-aligns the leading bar and top-aligns the trailing one.
    fn offset(self) -> f32 {
        match self {
            TickSide::Start => TICK_START,
            TickSide::End => TICK_END,
            TickSide::Inline => CONTENT_MARGIN,
        }
    }
}

fn shows(placement: SliderTickPlacement, side: TickSide) -> bool {
    match placement {
        SliderTickPlacement::None => false,
        SliderTickPlacement::TopLeft => side == TickSide::Start,
        SliderTickPlacement::BottomRight => side == TickSide::End,
        SliderTickPlacement::Outside => side != TickSide::Inline,
        SliderTickPlacement::Inline => side == TickSide::Inline,
    }
}

fn shell(
    theme: FluentTheme,
    header: Prop<Option<SharedString>>,
    value: Prop<f64>,
    settings: SliderSettings,
    change: Rc<dyn Fn(f64)>,
    commit: Option<Rc<dyn Fn(f64)>>,
) -> View {
    let palette = theme.palette;
    let vertical = settings.orientation.get_untracked() == SliderOrientation::Vertical;
    let length = signal(0.0_f32);
    let drag = stored(None::<Drag>);
    let finger = stored(None::<u32>);
    let held = signal(false);
    let over = signal(false);
    let thumb_over = signal(false);
    let pending = signal(None::<f64>);
    // The keyboard's `UpdateThumbToolTipVisibility(TRUE, Keyboard)`: once a key
    // moves the slider the tooltip stays until focus leaves, as WinUI's does.
    let keyed = signal(false);
    let hit = element_ref();
    // A Stored handle is Copy and an Rc is not: the helpers below are
    // captured by one closure per event, so they hold the callbacks this way.
    let change = stored(change);
    let commit = stored(commit);

    let range = move || span(settings.min.get(), settings.max.get());
    let low = move || range().0;
    let high = move || range().1;
    let grid = move || {
        SnapGrid::new(
            settings.min.get(),
            settings.max.get(),
            settings.snaps_to.get(),
            settings.step.get(),
            settings.tick_frequency.get(),
        )
    };
    // The value the slider draws: the drag's proposal until the caller answers
    // it, then the caller's own.
    let shown = move || {
        let (low, high) = range();
        bounded(pending.get().unwrap_or_else(|| value.get()), low, high)
    };
    // The thumb's travel: `UpdateTrackLayout` scales `track - thumb`, which
    // keeps the 18 DIP thumb inside the track at both ends.
    let travel = move || (length.get() - THUMB_SIZE).max(0.0);
    let offset = move || fraction(shown(), low(), high()) * travel();
    let thumb_origin = move || axis_origin(travel(), offset(), vertical);
    // WinUI places the tooltip 20 DIP from the thumb for a pointer and 12 for
    // the keyboard (`DEFAULT_MOUSE_OFFSET` / `DEFAULT_KEYBOARD_OFFSET`). Touch
    // would be 44, but NSH's touch events don't say which device they come
    // from, so a drag always uses the pointer gap.
    let gap = move || {
        if held.get() {
            TOOLTIP_POINTER_GAP
        } else {
            TOOLTIP_KEYBOARD_GAP
        }
    };
    let paint_now = move || paint(palette, settings.disabled.get(), held.get(), over.get());
    let snap = move |next: f64| grid().snap(next);
    // The vertical track grows upward: WinUI puts its minimum at the bottom,
    // so a point's distance from the minimum end is measured from the bottom.
    let along = move |point: Point<Points>| {
        if vertical {
            length.get() - point.y.0
        } else {
            point.x.0
        }
    };
    // A press within the thumb's paint (which overhangs its box by 2 DIP) is a
    // thumb drag; anywhere else on the track jumps first.
    let is_on_thumb =
        move |position: f32| (position - (offset() + THUMB_SIZE / 2.0)).abs() <= THUMB_PAINT / 2.0;
    let propose = move |next: f64| {
        if !grid().changed(shown(), next) {
            return;
        }
        pending.set(Some(next));
        change.with(|answer| answer(next));
    };
    // A jump, a drag or a key changes the value and settles it at once: there
    // is nothing left to commit when no press is in progress.
    let apply = move |next: f64| {
        if grid().changed(shown(), next) {
            let answer = commit.get();
            change.with(|answer| answer(next));
            if !settings.disabled.get_untracked()
                && let Some(answer) = answer
            {
                answer(next);
            }
        }
    };
    let track_value = move |position: f32| {
        // `MoveThumbToPoint` uses distance past half a thumb over the travel.
        let travelled = travel();
        let fraction = if travelled <= 0.0 {
            0.0
        } else {
            ((position - THUMB_SIZE / 2.0) / travelled).clamp(0.0, 1.0)
        };
        snap(value_at(fraction, low(), high()))
    };
    let begin = move |position: f32| {
        let on_thumb = is_on_thumb(position);
        drag.replace(Some(Drag {
            from: position,
            value: shown(),
            on_thumb,
        }));
        held.set(true);
        if !on_thumb {
            propose(track_value(position));
        }
    };
    let advance = move |position: f32| {
        let Some(state) = drag.get() else { return };
        if !state.on_thumb {
            propose(track_value(position));
            return;
        }
        if position == state.from {
            // Releasing a stationary thumb must not re-snap a keyboard value.
            let (low, high) = range();
            propose(bounded(state.value, low, high));
            return;
        }
        let travelled = travel();
        if travelled <= 0.0 {
            return;
        }
        let (low, high) = (low(), high());
        let travelled = f64::from(travelled);
        let raw = state.value + f64::from(position - state.from) / travelled * (high - low);
        propose(snap(raw));
    };
    let finish = move |commit_it: bool| {
        let pressed = drag.replace(None).is_some();
        held.set(false);
        if !commit_it {
            pending.set(None);
            return;
        }
        if pressed && pending.get().is_some() {
            let next = shown();
            commit.with(|answer| {
                if let Some(answer) = answer {
                    answer(next);
                }
            });
        }
        // The caller answers `change` inside this press, so one render is
        // enough for its value to replace the proposal; a caller that keeps
        // the old value gets the old thumb back.
        after_render(move || {
            // The commit callback may remove this slider before the next frame.
            pending.try_set(None);
        });
    };
    effect(move || {
        if settings.disabled.get() {
            finger.replace(None);
            keyed.set(false);
            over.set(false);
            thumb_over.set(false);
            finish(false);
        }
    });
    let nudge = move |direction: f64, page: bool| {
        if settings.disabled.get_untracked() {
            return;
        }
        apply(grid().nudge(shown(), direction, page, settings.small_change.get()));
    };

    let ink = move || {
        if settings.disabled.get() {
            palette.disabled_text
        } else {
            palette.ink
        }
    };

    // `SliderTopHeaderMargin`: a 4 DIP gap under the header, which the
    // template leaves at the normal weight.
    let header_row = view()
        .pb(px(HEADER_GAP))
        .style_when(move || header.get().is_none(), |style| style.hidden())
        .pointer_events(PointerEvents::None)
        .child(
            text(move || header.get().unwrap_or_default())
                .text_size(px(14.0))
                .text_color(ink())
                .accessibility_elements_hidden(true),
        );

    // Tick bars. `OnTickPlacementChanged` shows one pair, all of them
    // (`Outside`) or the bar inside the rail (`Inline`); the marks come from
    // `TickFrequency` and follow a changed range.
    let tick_layer = move |side: TickSide| {
        each(
            move || tick_ordinals(low(), high(), settings.tick_frequency.get()),
            |ordinal| *ordinal,
            move |ordinal, _| {
                let mark = move || {
                    let offset =
                        tick_fraction(ordinal.get(), low(), high(), settings.tick_frequency.get())
                            * travel();
                    axis_origin(travel(), offset, vertical) + (THUMB_SIZE - TICK_THICKNESS) / 2.0
                };
                view()
                    .absolute()
                    .pointer_events(PointerEvents::None)
                    .accessibility_elements_hidden(true)
                    .bg(move || {
                        let frame = paint_now();
                        if side == TickSide::Inline {
                            frame.inline
                        } else {
                            frame.tick
                        }
                    })
                    .style_with(move |style| {
                        if vertical {
                            style.w(px(TICK_LENGTH)).h(px(TICK_THICKNESS))
                        } else {
                            style.w(px(TICK_THICKNESS)).h(px(TICK_LENGTH))
                        }
                    })
                    .left(move || px(if vertical { side.offset() } else { mark() }))
                    .top(move || px(if vertical { mark() } else { side.offset() }))
            },
        )
    };
    let tick_bar = move |side: TickSide| {
        view()
            .absolute()
            .inset(px(0.0))
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
            .style_when(
                move || !shows(settings.tick_placement.get(), side),
                |style| style.hidden(),
            )
            .child(tick_layer(side))
    };

    let rail = view()
        .absolute()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .rounded(px(TRACK_RADIUS))
        .bg(move || paint_now().rail)
        .style_when(
            move || vertical,
            |style| {
                style
                    .left(px(CONTENT_MARGIN))
                    .top(px(0.0))
                    .bottom(px(0.0))
                    .w(px(TRACK_THICKNESS))
            },
        )
        .style_when(
            move || !vertical,
            |style| {
                style
                    .top(px(CONTENT_MARGIN))
                    .left(px(0.0))
                    .right(px(0.0))
                    .h(px(TRACK_THICKNESS))
            },
        );

    // `HorizontalDecreaseRect`/`VerticalDecreaseRect`: the accent run from the
    // track's start to the thumb's near edge.
    let fill = view()
        .absolute()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .rounded(px(TRACK_RADIUS))
        .bg(move || paint_now().accent)
        .style_when(
            move || vertical,
            |style| {
                style
                    .left(px(CONTENT_MARGIN))
                    .bottom(px(0.0))
                    .w(px(TRACK_THICKNESS))
                    .h(move || px(offset()))
            },
        )
        .style_when(
            move || !vertical,
            |style| {
                style
                    .top(px(CONTENT_MARGIN))
                    .left(px(0.0))
                    .h(px(TRACK_THICKNESS))
                    .w(move || px(offset()))
            },
        );

    // The dot's `CommonStates`: 1.167 while disabled, 0.71 while the thumb is
    // dragged, 1.167 while it is hovered, 0.86 at rest.
    let dot_scale = move || {
        if settings.disabled.get() {
            DOT_HOVER_SCALE
        } else if drag.get().is_some_and(|state| state.on_thumb) {
            DOT_PRESSED_SCALE
        } else if thumb_over.get() {
            DOT_HOVER_SCALE
        } else {
            DOT_REST_SCALE
        }
    };
    let dot_ms = move || {
        if theme.reduced_motion() {
            0.0
        } else if thumb_over.get() || drag.get().is_some() {
            NORMAL_MS
        } else {
            FAST_MS
        }
    };
    let dot = view()
        .absolute()
        .left(px(INNER_INSET))
        .top(px(INNER_INSET))
        .w(px(INNER_SIZE))
        .h(px(INNER_SIZE))
        .rounded(px(INNER_SIZE / 2.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(move || paint_now().accent)
        .scale(dot_scale)
        .transition_transform()
        .duration(dot_ms)
        .ease_bezier(0.0, 0.0, 0.0, 1.0);
    // The thumb's template: an 18 DIP box whose `Border` paints 22 DIP with a
    // 1 DIP `SliderThumbBorderBrush`, holding the accent dot.
    let thumb = view()
        .absolute()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .style_when(
            move || vertical,
            |style| {
                style
                    .left(px((VERTICAL_WIDTH - THUMB_SIZE) / 2.0))
                    .top(px(0.0))
            },
        )
        .style_when(
            move || !vertical,
            |style| {
                style
                    .left(px(0.0))
                    .top(px((HORIZONTAL_HEIGHT - THUMB_SIZE) / 2.0))
            },
        )
        .w(px(THUMB_SIZE))
        .h(px(THUMB_SIZE))
        .style_when(
            move || vertical,
            |style| style.translate_y(move || px(thumb_origin())),
        )
        .style_when(
            move || !vertical,
            |style| style.translate_x(move || px(offset())),
        )
        .child(
            view()
                .absolute()
                .inset(px(-THUMB_OVERHANG))
                .rounded(px(THUMB_RADIUS))
                .border(px(THUMB_STROKE))
                .border_color(move || paint_now().thumb_edge)
                .bg(move || paint_now().thumb)
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .child(dot);

    // WinUI's "disambiguation UI": while the slider is pressed, or the keyboard
    // is moving it, a tooltip carries the value above the thumb (beside it when
    // vertical). Tick mode also needs the precision of the origin and tail;
    // the tooltip and accessibility text share the same four-place limit.
    let tooltip_open = move || !settings.disabled.get() && (held.get() || keyed.get());
    let tooltip_duration = if theme.reduced_motion() {
        0.0
    } else {
        TOOLTIP_FADE_MS
    };
    let tooltip = view()
        .absolute()
        .whitespace_nowrap()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .style_when(
            move || vertical,
            |style| {
                // Inset edges are clamped to the plot, so the gap comes from
                // the box's own padding after a percentage translate: the
                // right side of the box lands on the plot's left edge.
                style
                    .left(px(0.0))
                    .top(move || px(thumb_origin() + THUMB_SIZE / 2.0))
                    .pr(px(gap()))
                    .translate_x(relative(-1.0))
                    .translate_y(relative(-0.5))
            },
        )
        .style_when(
            move || !vertical,
            |style| {
                // The box's bottom lands on the plot's top edge, then the
                // padding leaves the gap above the thumb.
                style
                    .left(move || px(thumb_origin() + THUMB_SIZE / 2.0))
                    .bottom(px(0.0))
                    .pb(px((gap() - THUMB_TOP).max(0.0)))
                    .translate_x(relative(-0.5))
                    .translate_y(relative(-1.0))
            },
        )
        .opacity(move || if tooltip_open() { 1.0_f32 } else { 0.0_f32 })
        .transition_opacity()
        .duration(tooltip_duration)
        .child(
            view()
                .rounded(px(TOOLTIP_RADIUS))
                .style_with(move |style| palette.theme_shadow(style, TOOLTIP_SHADOW_DEPTH))
                .border(px(TOOLTIP_STROKE))
                .border_color(move || paint_now().tooltip_edge)
                .bg(move || paint_now().tooltip)
                .px(px(TOOLTIP_PAD_X))
                .pt(px(TOOLTIP_PAD_TOP))
                .pb(px(TOOLTIP_PAD_BOTTOM))
                .child(
                    text(move || grid().text(shown()))
                        .text_size(px(TOOLTIP_FONT))
                        .text_color(palette.ink),
                ),
        );

    let plot = view()
        .relative()
        .style_when(
            move || vertical,
            |style| style.w(px(VERTICAL_WIDTH)).flex_grow(1.0),
        )
        .style_when(
            move || !vertical,
            |style| style.w_full().h(px(HORIZONTAL_HEIGHT)),
        )
        .on_layout(move |bounds: &Bounds<Points>| {
            let measured = if vertical {
                bounds.size.height.0
            } else {
                bounds.size.width.0
            };
            if (length.get_untracked() - measured).abs() > 0.01 {
                length.set(measured);
            }
        })
        .on_mouse_enter(move |_: &MouseEvent| over.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            over.set(false);
            thumb_over.set(false);
        })
        .on_mouse_move(move |event: &MouseEvent| {
            // While a press drags, the thumb is where the pointer put it.
            if drag.get().is_some() {
                return;
            }
            let hovered = is_on_thumb(along(event.position));
            if hovered != thumb_over.get_untracked() {
                thumb_over.set(hovered);
            }
        })
        .on_touch(move |event: &TouchEvent| {
            for point in event.points.iter().filter(|point| point.changed) {
                let ours = finger.get() == Some(point.id);
                match event.phase {
                    TouchPhase::Start
                        if !ours
                            && finger.get().is_none()
                            && !settings.disabled.get_untracked() =>
                    {
                        finger.replace(Some(point.id));
                        hit.focus();
                        begin(along(point.location));
                    }
                    TouchPhase::Move if ours && !settings.disabled.get_untracked() => {
                        advance(along(point.location));
                    }
                    TouchPhase::End if ours && !settings.disabled.get_untracked() => {
                        finger.replace(None);
                        // The end event can be the only report of the final coordinate.
                        advance(along(point.location));
                        finish(!settings.disabled.get_untracked());
                    }
                    TouchPhase::Move | TouchPhase::End | TouchPhase::Cancel if ours => {
                        finger.replace(None);
                        finish(false);
                    }
                    _ => {}
                }
            }
        })
        .child(rail)
        .child(fill)
        .child(tick_bar(TickSide::Start))
        .child(tick_bar(TickSide::End))
        .child(tick_bar(TickSide::Inline))
        .child(thumb)
        .child(tooltip);

    // WinUI's keyboard: the arrows and the page keys step by `SmallChange` and
    // a tenth of the range, Home and End jump to the ends. Capture them so a
    // focused slider does not also scroll its page.
    let capture: Vec<Keystroke> = [
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
    ]
    .into_iter()
    .map(|key| Keystroke {
        key,
        modifiers: Modifiers::default(),
    })
    .collect();
    let increment = AccessibilityActionDef {
        name: "increment".into(),
        label: None,
    };
    let decrement = AccessibilityActionDef {
        name: "decrement".into(),
        label: None,
    };

    view()
        .element_ref(&hit)
        .flex_col()
        .style_when(move || vertical, |style| style.h_full().items_center())
        .style_when(move || !vertical, |style| style.w_full())
        .focusable(true)
        .role(AccessibilityRole::Adjustable)
        .disabled(settings.disabled)
        .optional_label(header)
        .accessibility_value(move || {
            Some(AccessibilityValue {
                min: Some(low() as f32),
                max: Some(high() as f32),
                now: Some(shown() as f32),
                text: Some(grid().text(shown()).into()),
                ..Default::default()
            })
        })
        .accessibility_actions(vec![increment, decrement])
        .on_accessibility_action(move |name: &str| match name {
            "increment" => nudge(1.0, false),
            "decrement" => nudge(-1.0, false),
            _ => {}
        })
        .capture_keys(KeyCapture::keys(capture))
        .on_key_down(move |event: &KeyEvent| {
            if settings.disabled.get_untracked()
                || event.modifiers.ctrl
                || event.modifiers.alt
                || event.modifiers.cmd
            {
                return;
            }
            match event.key.as_ref() {
                "ArrowRight" | "ArrowUp" => nudge(1.0, false),
                "ArrowLeft" | "ArrowDown" => nudge(-1.0, false),
                "PageUp" => nudge(1.0, true),
                "PageDown" => nudge(-1.0, true),
                "Home" => apply(low()),
                "End" => apply(high()),
                _ => return,
            }
            keyed.set(true);
        })
        .on_blur(move || keyed.set(false))
        .focus_visible(move |style| focus(style, palette))
        .child(header_row)
        .child(plot)
}

/// WinUI's `Slider`: a 4 DIP track whose accent fill runs to an 18 DIP thumb,
/// with an optional header, tick bars and automation value.
///
/// `header` is the label above the track and the control's accessible name,
/// like `Slider.Header`; it is hidden when `None`. `value` is the value the
/// slider shows; `change` proposes the next one and the caller owns the value,
/// so one signal can drive the slider and whatever it sets. Dragging proposes
/// whenever the value changes. [`fluent_slider_with_commit`] also reports when
/// the interaction settles.
///
/// A press on the track jumps the value to the pointer, a press on the thumb
/// drags from where it is, and both stop the thumb inside the track's ends.
/// The keyboard uses a separate interval (`SmallChange` for arrows, a tenth of
/// the range for PageUp and PageDown). In tick mode these follow `TickFrequency`;
/// Home and End always jump to the ends.
///
/// The example WinUI Gallery shows for this control pairs it with the value it
/// reports; see `docs/controls/slider.md`.
pub fn fluent_slider(
    header: impl Into<Prop<Option<SharedString>>>,
    value: impl Into<Prop<f64>>,
    settings: SliderSettings,
    change: impl Fn(f64) + 'static,
) -> View {
    shell(
        FluentTheme::current(),
        header.into(),
        value.into(),
        settings,
        Rc::new(change),
        None,
    )
}

/// [`fluent_slider`] with a `commit` callback for work too costly to do on
/// every move. It gets the new value once a press, key or automation action
/// settles it. Cancelled or disabled gestures do not commit.
pub fn fluent_slider_with_commit(
    header: impl Into<Prop<Option<SharedString>>>,
    value: impl Into<Prop<f64>>,
    settings: SliderSettings,
    change: impl Fn(f64) + 'static,
    commit: impl Fn(f64) + 'static,
) -> View {
    shell(
        FluentTheme::current(),
        header.into(),
        value.into(),
        settings,
        Rc::new(change),
        Some(Rc::new(commit)),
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
    fn the_thumb_travels_the_track_less_its_own_width() {
        // `UpdateTrackLayout`: `multiplier * (actualWidth - thumbWidth)`.
        let track = 200.0;
        let travel = track - THUMB_SIZE;
        assert_near(fraction(0.0, 0.0, 100.0) * travel, 0.0, "min is flush");
        assert_near(fraction(100.0, 0.0, 100.0) * travel, travel, "max is flush");
        assert_near(fraction(50.0, 0.0, 100.0) * travel, travel / 2.0, "halfway");
    }

    #[test]
    fn the_thumb_paints_the_templates_22_dip_box_around_its_18() {
        assert_eq!(THUMB_SIZE, 18.0);
        assert_eq!(THUMB_OVERHANG, 2.0);
        assert_eq!(THUMB_PAINT, 22.0);
        assert_eq!(THUMB_SIZE + THUMB_OVERHANG * 2.0, THUMB_PAINT);
        assert_eq!(THUMB_STROKE, 1.0);
        // The dot sits centred: 18 - 12, half of it on each side.
        assert_eq!(INNER_INSET, 3.0);
        assert_eq!(INNER_INSET * 2.0 + INNER_SIZE, THUMB_SIZE);
    }

    #[test]
    fn a_swapped_or_empty_range_still_has_a_span() {
        assert_near(fraction(5.0, 10.0, 0.0), 0.5, "swapped bounds");
        assert_near(fraction(5.0, 5.0, 5.0), 0.0, "empty range");
        assert_near(fraction(-1.0, 0.0, 10.0), 0.0, "below the range");
        assert_near(fraction(11.0, 0.0, 10.0), 1.0, "above the range");
        assert_eq!(value_at(0.0, 10.0, 0.0), 0.0);
        assert_eq!(value_at(1.0, 10.0, 0.0), 10.0);
    }

    #[test]
    fn invalid_bounds_fall_back_and_invalid_values_are_bounded() {
        assert_eq!(span(f64::NAN, 1.0), (0.0, 100.0));
        assert_eq!(span(0.0, f64::INFINITY), (0.0, 100.0));
        assert_eq!(span(-f64::MAX, f64::MAX), (0.0, 100.0));
        assert_eq!(bounded(f64::NAN, 5.0, 8.0), 5.0);
        assert_eq!(bounded(f64::INFINITY, 5.0, 8.0), 8.0);
        assert_eq!(closest_step(2.0, 9.0, 10.0, 0.0), 8.0);
    }

    #[test]
    fn keyboard_uses_its_own_interval_and_reaches_a_short_final_step() {
        assert_eq!(closest_step(10.0, 51.0, 0.0, 100.0), 50.0);
        assert_eq!(keyboard_step(50.0, 1.0, 1.0, 0.0, 100.0), 51.0);
        assert_eq!(closest_step(20.0, 50.0, 0.0, 100.0), 40.0);
        assert_eq!(keyboard_step(40.0, 1.0, 10.0, 0.0, 100.0), 50.0);
        assert_eq!(keyboard_step(100.0, -1.0, 30.0, 0.0, 100.0), 90.0);
        assert_eq!(keyboard_step(90.0, 1.0, 30.0, 0.0, 100.0), 100.0);
        assert_eq!(keyboard_step(5.0, 1.0, 0.0, 5.0, 5.0), 5.0);
    }

    #[test]
    fn vertical_centres_move_up_from_the_minimum() {
        let travel = 100.0 - THUMB_SIZE;
        assert_near(
            axis_origin(travel, 0.2 * travel, true) + THUMB_SIZE / 2.0,
            74.6,
            "-30",
        );
        assert_near(
            axis_origin(travel, 0.8 * travel, true) + THUMB_SIZE / 2.0,
            25.4,
            "+30",
        );
    }

    #[test]
    fn snapping_follows_the_closest_step_and_keeps_the_lower_on_a_tie() {
        assert_eq!(closest_step(10.0, 804.0, 500.0, 1000.0), 800.0);
        assert_eq!(closest_step(10.0, 806.0, 500.0, 1000.0), 810.0);
        assert_eq!(
            closest_step(10.0, 805.0, 500.0, 1000.0),
            800.0,
            "a tie keeps the smaller step"
        );
        assert_eq!(closest_step(10.0, 999.0, 500.0, 1000.0), 1000.0);
        assert_eq!(
            closest_step(0.0, 3.7, 0.0, 10.0),
            3.7,
            "no step allows any value"
        );
    }

    #[test]
    fn offset_ticks_round_trip_through_the_track() {
        let actual = [(3.0, 23.0), (-3.0, 17.0)].map(|(min, max)| {
            let grid = SnapGrid::new(min, max, SliderSnapTo::Ticks, 1.0, 10.0);
            grid.snap(value_at(tick_fraction(1, min, max, 10.0), min, max))
        });
        assert_eq!(actual, [13.0, 7.0]);
    }

    #[test]
    fn offset_ticks_keep_short_ends_and_count_pages_from_the_current_tick() {
        let grid = SnapGrid::new(26.0, 3.0, SliderSnapTo::Ticks, 1.0, 10.0);
        assert_eq!(grid.snap(8.0), 3.0);
        assert_eq!(grid.snap(24.5), 23.0);
        assert_eq!(grid.snap(24.6), 26.0);
        assert_eq!(grid.nudge(26.0, -1.0, false, 1.0), 23.0);
        assert_eq!(grid.nudge(23.0, 1.0, false, 1.0), 26.0);
        assert_eq!(grid.nudge(14.0, -1.0, false, 1.0), 13.0);
        assert_eq!(grid.nudge(14.0, 1.0, false, 1.0), 23.0);
        let grid = SnapGrid::new(-3.0, 200.0, SliderSnapTo::Ticks, 1.0, 10.0);
        assert_eq!(grid.nudge(7.0, 1.0, true, 1.0), 27.0);
        assert_eq!(grid.nudge(27.0, -1.0, true, 1.0), 7.0);
        assert_eq!(grid.nudge(200.0, -1.0, true, 1.0), 187.0);
    }

    #[test]
    fn decimal_ticks_do_not_lose_the_last_mark_or_stall_on_reversal() {
        for (min, max) in [(0.0, 0.3), (1000.0, 1000.3), (-0.25, 0.05)] {
            let grid = SnapGrid::new(min, max, SliderSnapTo::Ticks, 1.0, 0.1);
            assert_eq!(tick_ordinals(min, max, 0.1), [0, 1, 2, 3]);
            let mut now = min;
            for index in 1..=3 {
                let fraction = tick_fraction(index, max, min, 0.1);
                let next = grid.nudge(now, 1.0, false, 1.0);
                assert!(next > now);
                assert_eq!(grid.snap(value_at(fraction, min, max)), next);
                assert_eq!(grid.nudge(next, -1.0, false, 1.0), now);
                now = next;
            }
            assert_eq!(now, max);
        }
        let grid = SnapGrid::new(-0.25, 0.05, SliderSnapTo::Ticks, 1.0, 0.1);
        assert_eq!(grid.text(grid.snap(-0.15)), "-0.15");
        let tiny = SnapGrid::new(0.0, 2e-10, SliderSnapTo::Ticks, 1.0, 1e-10);
        let next = tiny.nudge(0.0, 1.0, false, 1.0);
        assert!(tiny.changed(0.0, next));
        assert!(!tiny.changed(next, tiny.snap(next)));
    }

    #[test]
    fn unavailable_ticks_use_the_legacy_zero_based_grid() {
        for freq in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let grid = SnapGrid::new(3.0, 23.0, SliderSnapTo::Ticks, 10.0, freq);
            assert_eq!(grid.snap(13.0), 10.0);
            assert_eq!(grid.nudge(10.0, 1.0, false, 1.0), 11.0);
        }
        let grid = SnapGrid::new(3.0, 23.0, SliderSnapTo::StepValues, 10.0, 10.0);
        assert_eq!(grid.snap(13.0), 10.0);
        let grid = SnapGrid::new(-3.0, 2.0, SliderSnapTo::Ticks, 1.0, 10.0);
        assert_eq!(grid.snap(-0.5), -3.0);
        assert_eq!(grid.snap(0.0), 2.0);
        assert_eq!(grid.nudge(2.0, -1.0, false, 1.0), -3.0);
    }

    #[test]
    fn snaps_to_ticks_makes_the_tick_frequency_the_step() {
        let effective_step =
            |mode, step, frequency| SnapGrid::new(0.0, 100.0, mode, step, frequency).step;
        assert_eq!(effective_step(SliderSnapTo::StepValues, 1.0, 20.0), 1.0);
        assert_eq!(effective_step(SliderSnapTo::Ticks, 1.0, 20.0), 20.0);
        assert_eq!(
            effective_step(SliderSnapTo::Ticks, 1.0, 0.0),
            1.0,
            "without ticks the step still snaps"
        );
        assert_eq!(effective_step(SliderSnapTo::StepValues, 0.0, 20.0), 0.0);
    }

    #[test]
    fn tick_marks_run_from_min_by_the_frequency() {
        assert_eq!(tick_ordinals(0.0, 100.0, 20.0).len(), 6);
        assert_eq!(tick_ordinals(500.0, 1000.0, 10.0).len(), 51);
        assert!(tick_ordinals(0.0, 100.0, 0.0).is_empty());
        assert!(tick_ordinals(5.0, 5.0, 1.0).is_empty());
        assert_eq!(tick_ordinals(0.0, 100.0, 0.001).len(), MAX_TICKS as usize);
        assert_near(
            tick_fraction(5, 0.0, 100.0, 20.0),
            1.0,
            "the last tick reaches the end",
        );
    }

    #[test]
    fn tick_placement_picks_the_bars_the_template_shows() {
        assert!(!shows(SliderTickPlacement::None, TickSide::Inline));
        assert!(shows(SliderTickPlacement::TopLeft, TickSide::Start));
        assert!(!shows(SliderTickPlacement::TopLeft, TickSide::End));
        assert!(shows(SliderTickPlacement::BottomRight, TickSide::End));
        assert!(shows(SliderTickPlacement::Outside, TickSide::Start));
        assert!(shows(SliderTickPlacement::Outside, TickSide::End));
        assert!(
            !shows(SliderTickPlacement::Outside, TickSide::Inline),
            "Outside leaves the rail's inside bare"
        );
        assert!(shows(SliderTickPlacement::Inline, TickSide::Inline));
        assert!(!shows(SliderTickPlacement::Inline, TickSide::Start));
        assert_eq!(TickSide::Start.offset(), 6.0);
        assert_eq!(TickSide::End.offset(), 22.0);
        assert_eq!(TickSide::Inline.offset(), CONTENT_MARGIN);
    }

    #[test]
    fn automation_text_uses_the_steps_decimals() {
        assert_eq!(format_value(800.0, 10.0), "800");
        assert_eq!(format_value(3.5, 0.5), "3.5");
        assert_eq!(format_value(0.125, 0.125), "0.125");
        assert_eq!(format_value(7.0, 0.0), "7");
        assert_eq!(step_decimals(1.0), 0);
        assert_eq!(step_decimals(0.25), 2);
        assert_eq!(step_decimals(0.00001), 4);
    }

    #[test]
    fn states_follow_the_templates_tokens() {
        let standard = Palette::STANDARD;
        let rest = paint(standard, false, false, false);
        assert_eq!(rest.rail, TRACK_FILL);
        assert_eq!(rest.accent, standard.accent_fill);
        assert_eq!(rest.tick, TRACK_FILL);
        assert_eq!(
            paint(standard, false, false, true).accent,
            standard.accent_fill_hover
        );
        assert_eq!(
            paint(standard, false, true, true).accent,
            standard.accent_fill_pressed
        );
        let disabled = paint(standard, true, false, false);
        assert_eq!(disabled.rail, TRACK_FILL_DISABLED);
        assert_eq!(disabled.accent, standard.accent_fill_disabled);
        assert_eq!(disabled.tick, TRACK_FILL_DISABLED);
    }

    #[test]
    fn high_contrast_uses_the_foreground_and_the_highlight() {
        let hc = FluentTheme::system().with_high_contrast_preview().palette();
        assert!(hc.high_contrast);
        let rest = paint(hc, false, false, false);
        assert_eq!(rest.rail, hc.ink);
        assert_eq!(rest.accent, hc.action);
        assert_eq!(rest.tick, hc.ink);
        let disabled = paint(hc, true, false, false);
        assert_eq!(disabled.rail, hc.disabled_text);
        assert_eq!(disabled.accent, hc.disabled_text);
    }
}
