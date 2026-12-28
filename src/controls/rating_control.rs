//! WinUI's `RatingControl`: a row of stars that fills to the value, previews
//! the value under the pointer and clears when the same star is pressed again.
//!
//! The numbers come from `RatingControl.cpp` (`RatingControlFontSizeForRendering`,
//! `c_captionSpacing`, `c_mouseOverScale`, `c_noPointerOverMagicNumber`) and the
//! colours from `RatingControl_themeresources.xaml`. WinUI fills the stars by
//! stacking two item layers — a background of `UnsetGlyph` stars and a
//! foreground of filled ones clipped to the value — so a fractional value
//! leaves one star half filled; the same two layers are drawn here.
//!
//! Two things make the control more than a range input: pressing the star the
//! value already sits on clears it (`IsClearEnabled`), and a drag rates where
//! it is released.
//!
//! The scale expression WinUI starts on every star (`ApplyScaleExpressionAnimation`)
//! can grow the star under the pointer, and WinUI 2 does: its
//! `OnPointerMovedOverBackgroundStackPanel` writes `starsScaleFocalPoint` on
//! every move. On the WinUI 3 line nothing writes it after construction — the
//! moved handler stores `m_mousePercentage` and nothing else, so the focal point
//! stays at `c_noPointerOverMagicNumber` and the expression always clamps to its
//! `max(.., 0.5)` floor. Every star therefore draws at half its 32 DIP box and
//! hovering changes the fill and the state brush only; this port follows WinUI
//! 3.

use std::rc::Rc;

use nsh_core::element::ImageSrc;
use nsh_core::keymap::{Key, Keystroke, Modifiers};
use nsh_core::prelude::*;
use nsh_core::{
    AccessibilityActionDef, AccessibilityValue, ClipInset, KeyCapture, TouchEvent, TouchPhase,
};

use super::interaction::focus;
use crate::icons::{IconStyle, icon_variant};
use crate::theme::{FluentTheme, Palette, edge, shade, veil};

/// `RatingControlFontSizeForRendering`: the 32 DIP box one star occupies.
const FONT_SIZE: f32 = 32.0;
/// `ActualRatingFontSize()`: `RenderingRatingFontSize() / 2`, the distance
/// between neighbouring star centres beyond `ItemSpacing`.
const ITEM_SIZE: f32 = FONT_SIZE / 2.0;
/// The template's `Margin="-8,-8,0,0"` on both item templates: half the
/// difference between the glyph box and the size a star actually draws at.
const ITEM_MARGIN: f32 = (ITEM_SIZE - FONT_SIZE) / 2.0;
/// `c_captionSpacing`: the gap after the last star's glyph box.
const CAPTION_SPACING: f32 = 12.0;
/// `c_noPointerOverMagicNumber`: the x the pointer properties hold when no
/// pointer is over the band.
const NO_POINTER: f32 = -100.0;
/// The `max(.., 0.5)` floor of WinUI's scale expression, which is what the
/// expression always evaluates to on the WinUI 3 line, so it is also the size
/// every star draws at: half of its 32 DIP box (`ActualRatingFontSize`).
const REST_SCALE: f32 = 0.5;
/// `c_noValueSetSentinel`: `Value` when nothing is set. WinUI reports both `0`
/// and `-1` as this, so "no stars" is never a rating of zero.
const UNSET: f64 = -1.0;
/// `RatingControlSelectedForeground` is `AccentFillColorDefaultBrush`, and the
/// two pointer-over placeholders are `ControlAltFillColorTertiaryBrush`.
const POINTER_OVER_FILL: AdaptiveColor = edge(shade(15.0 / 255.0), veil(11.0 / 255.0));
/// The caption's 14 DIP is `CaptionTextBlockStyle`'s size, which the template
/// borrows through `TextLineBounds="TrimToBaseline"`.
const CAPTION_SIZE: f32 = 14.0;
/// `CalculateTotalRatingControlWidth` puts the caption `c_captionSpacing` past
/// the row; the last glyph box overhangs 8 DIP, so the template's own 4 DIP
/// redline is what is left.
const CAPTION_GAP: f32 = CAPTION_SPACING;

/// WinUI's `RatingControl` properties, minus `ItemInfo` and `Value`, which the
/// entry points take.
#[derive(Clone, Copy, Debug)]
pub struct RatingControlSettings {
    /// `MaxRating`: how many stars, at least one.
    pub max_rating: Prop<i32>,
    /// `InitialSetValue`: what a key sets when nothing is set yet.
    pub initial_set_value: Prop<i32>,
    /// `PlaceholderValue`: a hint shown until the value is set, such as an
    /// average. Negative shows nothing.
    pub placeholder_value: Prop<f64>,
    /// `IsClearEnabled`: pressing the value's own star clears it.
    pub is_clear_enabled: Prop<bool>,
    /// `IsReadOnly`: the stars still draw, but neither the pointer nor the
    /// keyboard changes them.
    pub is_read_only: Prop<bool>,
    /// `RatingControlItemSpacing`: the gap between star centres beyond the
    /// 16 DIP `ActualRatingFontSize`. Negative values tighten the row.
    pub item_spacing: Prop<f32>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
}

impl Default for RatingControlSettings {
    fn default() -> Self {
        Self {
            max_rating: Prop::from(5),
            initial_set_value: Prop::from(1),
            placeholder_value: Prop::from(UNSET),
            is_clear_enabled: Prop::from(true),
            is_read_only: Prop::from(false),
            item_spacing: Prop::from(8.0),
            disabled: Prop::from(false),
        }
    }
}

impl RatingControlSettings {
    /// WinUI's defaults: five stars, one on the first key, clear enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// `MaxRating`.
    pub fn max_rating(mut self, max_rating: impl Into<Prop<i32>>) -> Self {
        self.max_rating = max_rating.into();
        self
    }

    /// `InitialSetValue`.
    pub fn initial_set_value(mut self, initial_set_value: impl Into<Prop<i32>>) -> Self {
        self.initial_set_value = initial_set_value.into();
        self
    }

    /// `PlaceholderValue`.
    pub fn placeholder_value(mut self, placeholder_value: impl Into<Prop<f64>>) -> Self {
        self.placeholder_value = placeholder_value.into();
        self
    }

    /// `IsClearEnabled`.
    pub fn is_clear_enabled(mut self, is_clear_enabled: impl Into<Prop<bool>>) -> Self {
        self.is_clear_enabled = is_clear_enabled.into();
        self
    }

    /// `IsReadOnly`.
    pub fn is_read_only(mut self, is_read_only: impl Into<Prop<bool>>) -> Self {
        self.is_read_only = is_read_only.into();
        self
    }

    /// `RatingControlItemSpacing`.
    pub fn item_spacing(mut self, item_spacing: impl Into<Prop<f32>>) -> Self {
        self.item_spacing = item_spacing.into();
        self
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

/// The appearance one star row draws with, as WinUI's
/// `RatingControlStates` pick it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RatingState {
    /// `Set`: the value's own stars.
    Set,
    /// `PointerOverSet`: the preview over an already rated control.
    PointerOverSet,
    /// `Placeholder`: the hint is showing instead of a value.
    Placeholder,
    /// `PointerOverPlaceholder`, which the template also gives
    /// `PointerOverUnselected`: the preview over an unrated control.
    PointerOverPlaceholder,
    /// `Disabled`.
    Disabled,
}

impl RatingState {
    /// The foreground brush each `CommonStates` state sets on
    /// `ForegroundContentPresenter`, from `RatingControl_themeresources.xaml`.
    fn foreground(self, palette: Palette) -> AdaptiveColor {
        if palette.high_contrast {
            // `SystemControlHighlightAccentBrush`, `…BaseHighBrush` and
            // `SystemControlForegroundBaseMediumBrush`.
            return match self {
                Self::Set | Self::PointerOverSet => palette.action,
                Self::Placeholder => palette.ink,
                Self::PointerOverPlaceholder => palette.muted,
                Self::Disabled => palette.disabled_text,
            };
        }
        match self {
            // `RatingControlSelectedForeground`, which `PointerOverSet` repeats.
            Self::Set | Self::PointerOverSet => palette.accent_fill,
            // `RatingControlPlaceholderForeground`: `TextFillColorPrimary`.
            Self::Placeholder => palette.ink,
            // `RatingControlPointerOverPlaceholderForeground` and its
            // `PointerOverUnselected` twin.
            Self::PointerOverPlaceholder => POINTER_OVER_FILL,
            // `RatingControlDisabledSelectedForeground`.
            Self::Disabled => palette.disabled_text,
        }
    }
}

/// `ChangeRatingBy`: what one arrow key asks for. A fractional value loses its
/// fraction first, and stepping left off a fraction lands on the whole star.
fn change_rating_by(change: f64, value: f64, initial_set_value: i32) -> f64 {
    if change == 0.0 {
        return value;
    }
    if value == UNSET {
        return f64::from(initial_set_value);
    }
    if value.fract() != 0.0 {
        if change == -1.0 {
            value.trunc()
        } else {
            value.trunc() + change
        }
    } else {
        value + change
    }
}

/// `SetRatingTo`: the value a press or key asks for, or `None` when WinUI
/// suppresses the change entirely (pressing left with nothing set).
///
/// `from_pointer` separates a press on the star the value already sits on —
/// which clears — from an arrow key that reaches the maximum, which stays put.
fn set_rating_to(
    request: f64,
    old: f64,
    max_rating: i32,
    is_clear_enabled: bool,
    from_pointer: bool,
) -> Option<f64> {
    let rating = request.min(f64::from(max_rating)).max(0.0);
    // "The base case, and the you have no rating, and you pressed left case".
    if old <= UNSET && rating == 0.0 {
        return None;
    }
    let next = if !is_clear_enabled && rating <= 0.0 {
        // `IsClearEnabled=false` never leaves the first star empty.
        1.0
    } else if rating == old && is_clear_enabled && (rating != f64::from(max_rating) || from_pointer)
    {
        UNSET
    } else if rating > 0.0 {
        rating
    } else {
        UNSET
    };
    Some(next)
}

/// `CoerceValueBetweenMinAndMax`: a value the control can hold. Negative is the
/// unset sentinel and anything up to one star is one star.
fn coerce_value(value: f64, max_rating: i32) -> f64 {
    if value < 0.0 {
        UNSET
    } else if value <= 1.0 {
        1.0
    } else if value > f64::from(max_rating) {
        f64::from(max_rating)
    } else {
        value
    }
}

/// `CoercePlaceholderValueBetweenMinAndMax`. Unlike a value, a placeholder is
/// only a hint, so a fraction below one star survives.
fn coerce_placeholder(value: f64, max_rating: i32) -> f64 {
    let effective_max = max_rating.max(1);
    if value < 0.0 {
        UNSET
    } else if value > f64::from(effective_max) {
        f64::from(effective_max)
    } else {
        value
    }
}

/// `ActualRatingFontSize() * (starIndex + 0.5) + starIndex * ItemSpacing()`:
/// the centre of one star, in the row's coordinates.
fn star_center(index: usize, item_spacing: f32) -> f32 {
    ITEM_SIZE * (index as f32 + 0.5) + index as f32 * item_spacing
}

/// `CalculateActualRatingWidth()`: the width the stars occupy, which is the
/// hit area and the denominator of every pointer fraction.
fn rating_width(max_rating: i32, item_spacing: f32) -> f32 {
    let count = max_rating.max(0) as f32;
    (count * ITEM_SIZE + (count - 1.0) * item_spacing).max(0.0)
}

/// One glyph box's left edge, which overhangs the row by `ITEM_MARGIN` on both
/// ends: the template's `-8` margin on a 24 DIP pitch.
fn star_left(index: usize, item_spacing: f32) -> f32 {
    star_center(index, item_spacing) - FONT_SIZE / 2.0
}

/// `OnPointerReleasedBackgroundStackPanel`'s value for a release at `x`:
/// `ceil(x / ActualRatingWidth * MaxRating)`. Unlike the hover preview it takes
/// the raw x, with no first-item offset, so a release left of the band computes
/// under zero and clears a clearable row. `SetRatingTo` clamps the result.
fn release_value(x: f32, width: f32, max_rating: i32) -> f64 {
    (f64::from(x / width.max(1.0)) * f64::from(max_rating)).ceil()
}

/// How far each star's foreground is left unclipped: whole stars fill, the next
/// one takes the fraction, and the rest are cut away.
fn star_clip_width(index: usize, value: f64, font_size: f32) -> f32 {
    let index = index as f64;
    if index + 1.0 > value {
        if index < value {
            // A partial star keeps `value - floor(value)` of its width.
            font_size * (value - value.floor()) as f32
        } else {
            0.0
        }
    } else {
        font_size
    }
}

/// The `UnsetGlyph`/`Glyph` pair, as the Fluent System Icons that stand in for
/// `E734` and `E735` at the template's 32 DIP.
///
/// The pack draws each icon inside a padded `0 0 32 32` box: the star's ink
/// spans `3.4512, 2.7202` to `28.5488, 28.4041`. WinUI's glyph fills its em box,
/// so the box is retightened to the ink here: the star then paints
/// `FONT_SIZE` wide, and the resting scale of `0.5` makes it `ActualRatingFontSize`
/// — the 16 DIP `CalculateStarCenter` spaces. Without this the star would draw
/// at 78 % of the cell and the row would read as sparse.
fn glyph(style: IconStyle) -> ImageSrc {
    icon_variant("star", FONT_SIZE as u16, style, None)
        .and_then(|variant| variant.svg_markup().ok())
        .map(|markup| ImageSrc::svg_markup(&tighten(&markup)))
        .unwrap_or_else(|| ImageSrc::svg_markup(FALLBACK_STAR))
}

/// `INK_BOX` is where the pinned star's ink sits in its padded 32 DIP box.
const INK_BOX: &str = "viewBox=\"3.4512 2.7202 25.0976 25.6839\"";

fn tighten(markup: &str) -> String {
    if markup.contains("viewBox=\"0 0 32 32\"") {
        markup.replacen("viewBox=\"0 0 32 32\"", INK_BOX, 1)
    } else {
        markup.to_owned()
    }
}

/// Drawn when the pinned icon pack cannot produce the star: the same outline,
/// so a broken pack still shows a rating rather than nothing.
const FALLBACK_STAR: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\">\
<path fill=\"currentColor\" d=\"M16 3.5 19.7 11.2 28.2 12.3 22 18.4 23.5 26.8 16 22.7 8.5 26.8 10 18.4 3.8 12.3 12.3 11.2Z\"/></svg>";

/// What every star of one row shares: the two glyphs, the state and value it
/// draws, and the template's spacing.
#[derive(Clone)]
struct StarRow {
    palette: Palette,
    filled: ImageSrc,
    outline: ImageSrc,
    state: Signal<RatingState>,
    value: Signal<f64>,
    item_spacing: Prop<f32>,
}

impl StarRow {
    /// One star: the quiet `UnsetGlyph` underneath and the filled glyph over it
    /// cut to the value. Both draw at `REST_SCALE`, the floor WinUI's expression
    /// sits on, which is what makes the 32 DIP box paint the 16 DIP of ink
    /// `CalculateStarCenter` spaces.
    fn cell(&self, index: ReadSignal<usize>) -> View {
        let palette = self.palette;
        let spacing = self.item_spacing;
        let value = self.value;
        let (filled, outline) = (self.filled.clone(), self.outline.clone());
        let clip = move || {
            let width = star_clip_width(index.get(), value.get(), FONT_SIZE);
            ClipInset::new().right(px(FONT_SIZE - width))
        };
        let state = self.state;
        view()
            .absolute()
            .left(move || px(star_left(index.get(), spacing.get())))
            .top(px(0.0))
            .size(px(FONT_SIZE))
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
            .scale(REST_SCALE)
            .child(svg(outline).size(px(FONT_SIZE)).text_color(palette.muted))
            .child(
                view()
                    .absolute()
                    .inset(px(0.0))
                    .pointer_events(PointerEvents::None)
                    .clip_path(clip)
                    .child(
                        svg(filled)
                            .size(px(FONT_SIZE))
                            .text_color(move || state.get().foreground(palette)),
                    ),
            )
    }
}

/// WinUI's pointer fields: `m_isPointerOver`, `m_isPointerDown` and the x the
/// preview divides. Every way a pointer can end — the mouse leaving, a touch
/// lifting, a cancel — puts the pointer state back. A preview that kept `over`
/// while the x fell to its `-100` floor would compute a negative fill and blank
/// the stars.
#[derive(Clone, Copy)]
struct Hover {
    over: Signal<bool>,
    held: Signal<bool>,
    pointer: Signal<f32>,
}

impl Hover {
    fn new() -> Self {
        Self {
            over: signal(false),
            held: signal(false),
            pointer: signal(NO_POINTER),
        }
    }

    /// `OnPointerEnteredBackgroundStackPanel` and `OnPointerMovedOver...`:
    /// `inside` while the pointer is still on the star band.
    fn track(&self, x: f32, width: f32) {
        let inside = x < width;
        self.over.set(inside);
        if inside {
            self.pointer.set(x);
        } else if !self.held.get_untracked() {
            self.pointer.set(NO_POINTER);
        }
    }

    /// `OnPointerExited...`: XAML suppresses the exit while the control holds
    /// the pointer, so a drag that leaves the band keeps previewing until it is
    /// released.
    fn leave(&self) {
        if self.held.get_untracked() {
            return;
        }
        self.over.set(false);
        self.pointer.set(NO_POINTER);
    }

    /// `OnPointerReleased`: the press ends where the pointer is let go. A mouse
    /// is still on the band afterwards and keeps its pointer-over state, as
    /// `m_isPointerOver` survives a release; a finger has nothing hovering once
    /// it lifts, so its preview ends here.
    fn release(&self, x: f32, width: f32, hovering: bool) {
        self.held.set(false);
        if hovering && (0.0..width).contains(&x) {
            self.over.set(true);
            self.pointer.set(x);
        } else {
            self.over.set(false);
            self.pointer.set(NO_POINTER);
        }
    }

    /// A gesture was cancelled or taken away: nothing rates and the next press
    /// starts clean. XAML's `PointerCancelled` only resets.
    fn lift(&self) {
        self.held.set(false);
        self.over.set(false);
        self.pointer.set(NO_POINTER);
    }
}

/// `UpdateRatingItemsAppearance`'s value while the pointer is over the band:
/// `ceil((x - firstItemOffset) / ActualRatingWidth * MaxRating)`, where the
/// first item's offset is the template's `-8` margin. `None` when no pointer
/// is over the band — the caller shows the value (or placeholder) instead.
///
/// The two inputs must be cleared together: the pointer x falls back to its
/// `-100` floor whenever `over` is cleared, and `preview_value(true, -100.0,
/// ..)` is negative, which would clip every star away. `Hover` keeps the pair
/// in one type so no path can clear only one of them.
fn preview_value(over: bool, pointer: f32, width: f32, max: i32) -> Option<f64> {
    if !over {
        return None;
    }
    let fraction = f64::from((pointer - ITEM_MARGIN) / width.max(1.0));
    // `OnPointerReleased` divides the raw x and takes `ceil`, so the band's
    // last pixels compute past `MaxRating`; every star is full either way, and
    // the state only asks whether the preview is at least one star.
    Some((fraction * f64::from(max)).ceil().min(f64::from(max)))
}

fn shell(
    theme: FluentTheme,
    caption: Prop<Option<SharedString>>,
    value: Prop<f64>,
    settings: RatingControlSettings,
    change: impl Fn(f64) + 'static,
) -> View {
    let palette = theme.palette;
    let change: Rc<dyn Fn(f64)> = Rc::new(change);
    let hover = Hover::new();

    // The value the row draws: WinUI coerces it once, and everything below
    // reads the coercion so a caller's raw fraction cannot skew the geometry.
    let max_rating = move || settings.max_rating.get().max(1);
    let shown = move || {
        let placeholder = coerce_placeholder(settings.placeholder_value.get(), max_rating());
        let value = coerce_value(value.get(), max_rating());
        if value != UNSET { value } else { placeholder }
    };
    let width = move || rating_width(max_rating(), settings.item_spacing.get());
    // A press or a key asks for a value; the caller owns it, so a caller that
    // refuses leaves the row where it was.
    let propose: Rc<dyn Fn(f64)> = Rc::new(move |next: f64| {
        let current = coerce_value(value.get_untracked(), max_rating());
        if next != current {
            change(next);
        }
    });
    let commit_pointer: Rc<dyn Fn(f32)> = {
        let propose = Rc::clone(&propose);
        Rc::new(move |x: f32| {
            if settings.is_read_only.get_untracked() || settings.disabled.get_untracked() {
                return;
            }
            let target = release_value(x, width(), max_rating());
            let old = coerce_value(value.get_untracked(), max_rating());
            if let Some(next) = set_rating_to(
                target.ceil(),
                old,
                max_rating(),
                settings.is_clear_enabled.get_untracked(),
                true,
            ) {
                propose(next);
            }
        })
    };
    let nudge: Rc<dyn Fn(f64)> = {
        let propose = Rc::clone(&propose);
        Rc::new(move |step: f64| {
            if settings.is_read_only.get_untracked() || settings.disabled.get_untracked() {
                return;
            }
            let old = coerce_value(value.get_untracked(), max_rating());
            let requested = change_rating_by(step, old, settings.initial_set_value.get_untracked());
            if let Some(next) = set_rating_to(
                requested,
                old,
                max_rating(),
                settings.is_clear_enabled.get_untracked(),
                false,
            ) {
                propose(next);
            }
        })
    };
    // `SetRatingTo` for the two keys that jump to an end rather than step.
    let jump: Rc<dyn Fn(f64)> = {
        let propose = Rc::clone(&propose);
        Rc::new(move |request: f64| {
            // `OnKeyDown` guards every rating key — the arrows and these two
            // alike — with `!IsReadOnly()`.
            if settings.is_read_only.get_untracked() || settings.disabled.get_untracked() {
                return;
            }
            let old = coerce_value(value.get_untracked(), max_rating());
            if let Some(next) = set_rating_to(
                request,
                old,
                max_rating(),
                settings.is_clear_enabled.get_untracked(),
                false,
            ) {
                propose(next);
            }
        })
    };
    // `UpdateRatingItemsAppearance`: the pointer previews `ceil(fraction *
    // MaxRating)`, and an unset control falls back to its placeholder.
    let preview = move || {
        let pointing = hover.over.get() && !settings.is_read_only.get() && !settings.disabled.get();
        match preview_value(pointing, hover.pointer.get(), width(), max_rating()) {
            Some(previewed) => previewed,
            None => shown(),
        }
    };
    let state = move || {
        if settings.disabled.get() {
            return RatingState::Disabled;
        }
        let rated = coerce_value(value.get(), max_rating()) != UNSET;
        let pointing = hover.over.get() && !settings.is_read_only.get();
        match (pointing, rated) {
            (false, true) => RatingState::Set,
            (false, false) => RatingState::Placeholder,
            (true, true) => RatingState::PointerOverSet,
            // WinUI sends both pointer-over-unset states through
            // `PointerOverPlaceholder`'s glyph, so the two differ only in the
            // visual state, never in what is drawn.
            (true, false) => RatingState::PointerOverPlaceholder,
        }
    };
    let drawn = signal(0.0_f64);
    let drawn_state = signal(RatingState::Placeholder);
    effect(move || {
        drawn.set(preview());
        drawn_state.set(state());
    });
    // The scale focal point is the pointer's x while it is over the glyphs, and
    // `-100` — the far floor — the rest of the time. WinUI listens on the
    // background stack panel, which holds only the glyphs: the caption is a
    // sibling that cannot be hit, so hovering or clicking it rates nothing.
    let editable =
        move || !settings.is_read_only.get_untracked() && !settings.disabled.get_untracked();
    let track = move |x: f32| {
        if !editable() {
            return;
        }
        hover.track(x, width());
    };

    let indices = move || (0..max_rating().max(0) as usize).collect::<Vec<usize>>();
    let item_spacing = settings.item_spacing;
    let filled = glyph(IconStyle::Filled);
    let outline = glyph(IconStyle::Regular);
    let row = StarRow {
        palette,
        filled,
        outline,
        state: drawn_state,
        value: drawn,
        item_spacing,
    };
    let stars = view()
        .relative()
        .h(px(FONT_SIZE))
        .w(move || px(width()))
        .flex_shrink_0()
        // WinUI binds every pointer handler to `RatingBackgroundStackPanel`,
        // which holds only the glyphs; the caption beside it cannot be hit. The
        // band is therefore where a press, a hover and the drag preview happen.
        .on_mouse_enter(move |event: &MouseEvent| track(event.position.x.0))
        .on_mouse_move(move |event: &MouseEvent| track(event.position.x.0))
        .on_mouse_leave(move |_: &MouseEvent| hover.leave())
        .on_touch(move |event: &TouchEvent| {
            let Some(point) = event.points.iter().find(|point| point.changed) else {
                return;
            };
            let x = point.location.x.0;
            match event.phase {
                TouchPhase::Start => {
                    if editable() {
                        hover.held.set(true);
                        hover.track(x, width());
                    }
                }
                TouchPhase::Move => track(x),
                TouchPhase::End => {
                    // The one place a pointer rates. NSH reports `End` at the
                    // release position for every pointer, the mouse included,
                    // and keeps the touch path the gesture started on, so this
                    // is XAML's `PointerReleased` wherever the pointer is let
                    // go — inside the band, or out of it where a drag to the
                    // left computes under zero and clears the value. A press's
                    // `onPressUp` cannot stand in for it: the platform cancels
                    // the press once the pointer travels `PRESS_SLOP` (10 DIP),
                    // firing `PressUp` in the middle of a slow drag — and fires
                    // `PressUp` again when a capture is cancelled, where XAML's
                    // `PointerCancelled` must rate nothing. So no press handler
                    // rates here at all.
                    let held = hover.held.get_untracked();
                    let hovering = matches!(point.pointer_type, PointerType::Mouse);
                    if held {
                        commit_pointer(x);
                    }
                    hover.release(x, width(), hovering);
                }
                // A cancelled gesture, the mouse's capture loss included:
                // NSH still fires `PressUp` for it, which rates nothing now.
                TouchPhase::Cancel => hover.lift(),
            }
        })
        .child(each(indices, |i| *i, move |i, _| row.cell(i)));

    let caption_row = view()
        .style_when(move || caption.get().is_none(), |style| style.hidden())
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(
            text(move || caption.get().unwrap_or_default())
                .text_size(px(CAPTION_SIZE))
                .text_color(palette.muted),
        );

    // `Home` and `End` jump to the ends; the arrows step one star, and the
    // vertical pair does what the horizontal one does on a one-line control.
    let capture: Vec<Keystroke> = [
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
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
        .flex_row()
        .items_center()
        .self_start()
        .h(px(FONT_SIZE))
        .focusable(true)
        .role(AccessibilityRole::Adjustable)
        .disabled(settings.disabled)
        .optional_label(move || caption.get().filter(|caption| !caption.is_empty()))
        .accessibility_value(move || {
            let value = coerce_value(value.get(), max_rating());
            let now = if value == UNSET { 0.0 } else { value as f32 };
            Some(AccessibilityValue {
                min: Some(0.0),
                max: Some(max_rating() as f32),
                now: Some(now),
                text: Some(if value == UNSET {
                    format!("Not rated of {}", max_rating()).into()
                } else {
                    format!("{} of {}", value, max_rating()).into()
                }),
                ..Default::default()
            })
        })
        // A read-only row offers no step, which is also how the platform reads
        // `RangeValuePattern.IsReadOnly` back to assistive technologies.
        .accessibility_actions(move || {
            if settings.is_read_only.get() {
                Vec::new()
            } else {
                vec![increment.clone(), decrement.clone()]
            }
        })
        .on_accessibility_action({
            let nudge = Rc::clone(&nudge);
            move |name: &str| match name {
                "increment" => nudge(1.0),
                "decrement" => nudge(-1.0),
                _ => {}
            }
        })
        .capture_keys(KeyCapture::keys(capture))
        .on_key_down({
            let nudge = Rc::clone(&nudge);
            let jump = Rc::clone(&jump);
            move |event: &KeyEvent| {
                if event.modifiers.ctrl || event.modifiers.alt || event.modifiers.cmd {
                    return;
                }
                match event.key.as_ref() {
                    "ArrowRight" | "ArrowUp" => nudge(1.0),
                    "ArrowLeft" | "ArrowDown" => nudge(-1.0),
                    "Home" => jump(0.0),
                    "End" => jump(f64::from(max_rating())),
                    _ => {}
                }
            }
        })
        .group_named(GROUP)
        .focus_visible(move |style| focus(style, palette))
        .on_blur(move || hover.lift())
        .child(stars)
        .child(
            view()
                .ml(px(CAPTION_GAP))
                .style_when(move || caption.get().is_none(), |style| style.hidden())
                .child(caption_row),
        )
}

pub(super) const GROUP: &str = "fluent-rating-control";

/// WinUI's `RatingControl`: a row of stars that fills to `value`, previews
/// the value under the pointer and clears when the star the value sits on is
/// pressed again.
///
/// `caption` is the text after the stars, like `RatingControl.Caption`, and
/// also names the control for assistive technology; it is hidden when `None`.
/// `value` is the rating the control shows — `-1` or any negative number means
/// nothing is rated — and `change` proposes the next one, so the caller owns
/// the value.
///
/// Left and right, up and down step one star; Home clears and End fills the
/// row. Windows exposes a `Slider` control type with a range value, which NSH
/// supplies through `AccessibilityRole::Adjustable`.
///
/// The example WinUI Gallery shows for this control pairs a read-only rating
/// with a live one; see `docs/controls/rating-control.md`.
pub fn fluent_rating_control(
    caption: impl Into<Prop<Option<SharedString>>>,
    value: impl Into<Prop<f64>>,
    settings: RatingControlSettings,
    change: impl Fn(f64) + 'static,
) -> View {
    shell(
        FluentTheme::current(),
        caption.into(),
        value.into(),
        settings,
        change,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::element::Runtime;

    fn assert_near(actual: f32, expected: f32, what: &str) {
        assert!(
            (actual - expected).abs() < 0.01,
            "{what}: {actual} is not {expected}"
        );
    }

    #[test]
    fn five_stars_span_the_width_the_template_sets() {
        // `5 * 16 + 4 * 8`.
        assert_near(rating_width(5, 8.0), 112.0, "five stars");
        assert_near(rating_width(1, 8.0), 16.0, "one star has no spacing");
        assert_near(rating_width(3, 0.0), 48.0, "no spacing packs the rows");
        assert_near(rating_width(0, 8.0), 0.0, "no stars");
    }

    #[test]
    fn star_centres_follow_the_template_pitch() {
        // `ActualRatingFontSize * (i + 0.5) + i * ItemSpacing`.
        let centres: Vec<f32> = (0..5).map(|i| star_center(i, 8.0)).collect();
        let expected = [8.0, 32.0, 56.0, 80.0, 104.0];
        for (actual, expected) in centres.into_iter().zip(expected) {
            assert_near(actual, expected, "star centre");
        }
        // A star draws `ActualRatingFontSize` wide, so the last centre plus
        // half of that is exactly where the row ends.
        assert_near(
            star_center(4, 8.0) + ITEM_SIZE / 2.0,
            rating_width(5, 8.0),
            "right edge",
        );
    }

    #[test]
    fn glyph_boxes_overhang_the_row_by_the_template_margin() {
        for index in 0..5 {
            assert_near(
                star_left(index, 8.0),
                star_center(index, 8.0) - ITEM_SIZE,
                "the box's left edge is a whole `ItemSize` before the centre",
            );
        }
        assert_near(star_left(0, 8.0), -8.0, "first box margin");
        assert_near(
            star_left(4, 8.0) + FONT_SIZE,
            rating_width(5, 8.0) + 8.0,
            "last box margin",
        );
        assert_near(
            star_left(1, 8.0) - (star_left(0, 8.0) + FONT_SIZE),
            -8.0,
            "the template's negative spacing overlaps the boxes",
        );
    }

    #[test]
    fn every_star_draws_at_the_floor_of_a_focal_point_that_never_moves() {
        // WinUI 3 starts the same expression WinUI 2 does, but nothing writes
        // the `starsScaleFocalPoint` it reads: the moved handler only stores
        // `m_mousePercentage`, and `PointerExitedImpl` puts the focal point
        // back at `c_noPointerOverMagicNumber`. `-0.0005 * 0.8 * d^2 + 0.8`
        // with `d` measured from `-100` never rises to the floor the rest of
        // the control draws at, which is why a star keeps `REST_SCALE`.
        for index in 0..5 {
            let center = star_center(index, 8.0);
            let distance = center - NO_POINTER;
            let expression = -0.0005 * 0.8 * distance * distance + 0.8;
            assert!(
                expression < REST_SCALE,
                "the expression lifts star {index} to {expression}"
            );
        }
        // The constant is the expression's own `max(.., 0.5)` clamp, so the two
        // cannot drift apart.
        let farthest = -0.0005 * 0.8 * (0.0 - NO_POINTER).powi(2) + 0.8;
        assert_near(REST_SCALE, farthest.max(0.5), "the floor of the expression");
    }

    #[test]
    fn a_release_left_of_the_band_rates_under_zero() {
        let width = rating_width(5, 8.0);
        // `OnPointerReleased` divides the raw x: a drag 20 DIP out of the band
        // computes `ceil(-0.89)`, which `SetRatingTo` clamps to no stars.
        assert_near(release_value(-20.0, width, 5) as f32, -0.0, "outside");
        assert_near(release_value(0.0, width, 5) as f32, 0.0, "the edge");
        assert_near(release_value(1.0, width, 5) as f32, 1.0, "one DIP in");
        // The hover preview rounds up inside the band, and so does a release.
        assert_near(release_value(56.0, width, 5) as f32, 3.0, "the middle");
        assert_near(release_value(width, width, 5) as f32, 5.0, "the last DIP");
        // Past the right edge the fraction runs over `MaxRating` — the release
        // has no `min` of its own, and `SetRatingTo` is what clamps it, so a
        // drag that ends outside rates the maximum.
        assert_near(release_value(width + 40.0, width, 5) as f32, 7.0, "past");
        assert_eq!(
            set_rating_to(release_value(152.0, width, 5), 3.0, 5, true, true),
            Some(5.0)
        );
    }

    #[test]
    fn a_fractional_value_fills_one_star_partly() {
        assert_near(star_clip_width(0, 3.0, FONT_SIZE), FONT_SIZE, "filled");
        assert_near(star_clip_width(2, 3.0, FONT_SIZE), FONT_SIZE, "filled");
        assert_near(star_clip_width(3, 3.0, FONT_SIZE), 0.0, "empty");
        assert_near(star_clip_width(3, 3.25, FONT_SIZE), 8.0, "a quarter star");
        assert_near(star_clip_width(3, 3.5, FONT_SIZE), 16.0, "a half star");
        assert_near(star_clip_width(0, 0.0, FONT_SIZE), 0.0, "nothing rated");
    }

    #[test]
    fn pressing_the_value_star_clears_and_a_max_key_holds() {
        // A press on the star the value already sits on clears it.
        assert_eq!(set_rating_to(3.0, 3.0, 5, true, true), Some(UNSET));
        // A key at the maximum holds it: only a press clears a full row.
        assert_eq!(set_rating_to(5.0, 5.0, 5, true, false), Some(5.0));
        // ...while a press on the fifth star does clear.
        assert_eq!(set_rating_to(5.0, 5.0, 5, true, true), Some(UNSET));
        // Pressing left with nothing rated asks for nothing.
        assert_eq!(set_rating_to(0.0, UNSET, 5, true, true), None);
        // ...but a press on any star rates.
        assert_eq!(set_rating_to(1.0, UNSET, 5, true, true), Some(1.0));
    }

    #[test]
    fn clearing_disabled_never_leaves_the_row_empty() {
        assert_eq!(set_rating_to(0.0, UNSET, 5, false, true), None);
        assert_eq!(set_rating_to(0.0, 2.0, 5, false, true), Some(1.0));
        assert_eq!(set_rating_to(4.0, 4.0, 5, false, false), Some(4.0));
    }

    #[test]
    fn a_key_steps_one_whole_star_and_reaches_the_maximum() {
        // A fractional value loses its fraction on the first step.
        assert_eq!(change_rating_by(1.0, 2.5, 1), 3.0);
        assert_eq!(change_rating_by(-1.0, 2.5, 1), 2.0);
        // A whole value just steps.
        assert_eq!(change_rating_by(1.0, 2.0, 1), 3.0);
        assert_eq!(change_rating_by(-1.0, 2.0, 1), 1.0);
        // Nothing rated starts at `InitialSetValue`.
        assert_eq!(change_rating_by(1.0, UNSET, 3), 3.0);
        assert_eq!(change_rating_by(-1.0, UNSET, 3), 3.0);
    }

    #[test]
    fn values_coerce_to_one_star_or_the_unset_sentinel() {
        assert_eq!(coerce_value(-2.0, 5), UNSET);
        assert_eq!(coerce_value(0.0, 5), 1.0);
        assert_eq!(coerce_value(0.5, 5), 1.0);
        assert_eq!(coerce_value(3.25, 5), 3.25);
        assert_eq!(coerce_value(9.0, 5), 5.0);
        // A placeholder keeps its fraction, unlike a value.
        assert_eq!(coerce_placeholder(-1.0, 5), UNSET);
        assert_eq!(coerce_placeholder(0.5, 5), 0.5);
        assert_eq!(coerce_placeholder(4.25, 5), 4.25);
        assert_eq!(coerce_placeholder(9.0, 5), 5.0);
        // `MaxRating` mid-coercion must not force the sentinel.
        assert_eq!(coerce_placeholder(2.0, 0), 1.0);
    }

    #[test]
    fn the_state_matrix_matches_the_companion_visual_states() {
        let palette = Palette::STANDARD;
        assert_eq!(
            state_foreground(RatingState::Set, palette),
            palette.accent_fill
        );
        assert_eq!(
            state_foreground(RatingState::PointerOverSet, palette),
            palette.accent_fill,
            "PointerOverSet repeats Set"
        );
        assert_eq!(
            state_foreground(RatingState::Placeholder, palette),
            palette.ink
        );
        assert_eq!(
            state_foreground(RatingState::PointerOverPlaceholder, palette),
            POINTER_OVER_FILL
        );
        assert_eq!(
            state_foreground(RatingState::Disabled, palette),
            palette.disabled_text
        );
    }

    fn state_foreground(state: RatingState, palette: Palette) -> AdaptiveColor {
        state.foreground(palette)
    }

    #[test]
    fn high_contrast_uses_the_system_brushes() {
        let palette = FluentTheme::system().with_high_contrast_preview().palette();
        assert_eq!(
            state_foreground(RatingState::Set, palette),
            palette.action,
            "SystemControlHighlightAccentBrush"
        );
        assert_eq!(
            state_foreground(RatingState::Placeholder, palette),
            palette.ink,
            "SystemControlForegroundBaseHighBrush"
        );
        assert_eq!(
            state_foreground(RatingState::PointerOverPlaceholder, palette),
            palette.muted,
            "SystemControlForegroundBaseMediumBrush"
        );
        assert_eq!(
            state_foreground(RatingState::Disabled, palette),
            palette.disabled_text,
            "SystemColorGrayTextColor"
        );
    }

    #[test]
    fn a_lifted_touch_ends_the_preview_a_held_drag_keeps() {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let width = rating_width(5, 8.0);
        // A finger on the third star previews that star...
        let hover = Hover::new();
        hover.held.set(true);
        hover.track(star_center(2, 8.0), width);
        assert!(hover.over.get(), "the finger is over the band");
        assert_near(hover.pointer.get(), star_center(2, 8.0), "the touch");
        // ...and lifting it ends the preview. Keeping `over` there while the
        // pointer x fell back to its floor would compute a negative fill and
        // blank a value the release had just committed.
        hover.release(star_center(2, 8.0), width, false);
        assert!(!hover.over.get(), "a lifted touch still previews");
        assert_near(hover.pointer.get(), NO_POINTER, "the x after a lift");
        assert!(!hover.held.get(), "the press ended");

        // The mouse stays on the band after it lets go, so its pointer-over
        // state stays too — `m_isPointerOver` survives a release.
        let hover = Hover::new();
        hover.held.set(true);
        hover.track(star_center(2, 8.0), width);
        hover.release(star_center(2, 8.0), width, true);
        assert!(hover.over.get(), "a released mouse is still over the band");
        assert_near(hover.pointer.get(), star_center(2, 8.0), "the release x");
        assert!(!hover.held.get(), "the press ended");
        // ...but not when it let go outside the band.
        let hover = Hover::new();
        hover.held.set(true);
        hover.track(star_center(2, 8.0), width);
        hover.release(-60.0, width, true);
        assert!(!hover.over.get(), "the release outside is off the band");
        assert_near(hover.pointer.get(), NO_POINTER, "the x outside");

        // A mouse that leaves while it still holds the band keeps previewing:
        // XAML suppresses the exit while the control holds the pointer.
        let hover = Hover::new();
        hover.held.set(true);
        hover.track(star_center(2, 8.0), width);
        hover.leave();
        assert!(hover.over.get(), "a held drag stopped previewing");
        assert_near(hover.pointer.get(), star_center(2, 8.0), "a held drag");
        // A cancel takes the press and the preview away; the next press starts
        // clean and rates.
        hover.lift();
        assert!(!hover.over.get(), "a cancel kept the preview");
        assert!(!hover.held.get(), "a cancel kept the press");
        assert_near(hover.pointer.get(), NO_POINTER, "the x after a cancel");
    }

    #[test]
    fn a_pointer_previews_whole_stars_and_nothing_at_the_floor() {
        let width = rating_width(5, 8.0);
        // No pointer over the band: the caller shows the value instead.
        assert_eq!(preview_value(false, NO_POINTER, width, 5), None);
        assert_eq!(preview_value(false, 56.0, width, 5), None);
        // Under the pointer: `ceil((x + 8) / 112 * 5)`. Centres and edges.
        assert_eq!(preview_value(true, 8.0, width, 5), Some(1.0));
        assert_eq!(preview_value(true, 56.0, width, 5), Some(3.0));
        assert_eq!(preview_value(true, 104.0, width, 5), Some(5.0));
        assert_eq!(preview_value(true, width, width, 5), Some(5.0));
        // This is the blank row's arithmetic: `over` left set while the pointer
        // x fell back to its floor yields a negative fill. The fix is to
        // clear `over` whenever the pointer x is reset, so this branch is
        // never reached — `preview_value(false, ..)` is `None`.
        assert_eq!(preview_value(true, NO_POINTER, width, 5), Some(-4.0));
    }
}
