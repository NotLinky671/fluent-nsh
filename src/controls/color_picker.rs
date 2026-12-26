//! WinUI's `ColorPicker`: a hue/saturation spectrum (a box or a ring), a value
//! slider, an optional alpha slider and preview, and the RGB/HSV/hex text
//! fields behind the More button. The geometry, the input rules and the
//! colours follow `ColorPicker.xaml`, `ColorSpectrum.xaml`,
//! `ColorPickerSlider.cpp` and `ColorConversion.cpp`.
//!
//! The spectrum is always drawn at full value, as WinUI does: value only
//! changes the gradient of the third-dimension slider. Hue is kept in a
//! signal separate from the RGB colour so a drag through grey does not lose
//! the hue the user was on; the colour prop stays the single source of truth
//! for the rest of the app.

use std::rc::Rc;

use nsh_base::SelectItem;
use nsh_core::element::Style;
use nsh_core::keymap::{Key, Keystroke, Modifiers};
use nsh_core::prelude::*;
use nsh_core::{
    AccessibilityActionDef, AccessibilityValue, Gradient, GradientKind, GradientSize, KeyCapture,
    PropertyValue, StyleKey, TouchEvent, TouchPhase,
};

use super::combo_box::combo_box_field;
use super::interaction::{activation_key, button_activation_keys, focus};
use super::text_box::{TextBoxSettings, fluent_text_box};
use super::text_field::fluent_glyph;
use crate::theme::{FluentTheme, Palette, edge, shade, veil};

/// The root grid's vertical padding (`Padding="0,4"`).
const PADDING_V: f32 = 4.0;
/// `ColorPickerVerticalOrientationMinWidth` / `MaxWidth`.
const MIN_WIDTH: f32 = 312.0;
const MAX_WIDTH: f32 = 392.0;
/// The spectrum's own minimum and maximum (`ColorSpectrum`).
const SPECTRUM_MIN: f32 = 256.0;
const SPECTRUM_MAX: f32 = 336.0;
/// The spectrum's corner radius and the 2 DIP `ColorPickerBorderStyle`.
const SPECTRUM_RADIUS: f32 = 4.0;
const SPECTRUM_BORDER: f32 = 2.0;
const SPECTRUM_ROW_GAP: f32 = 16.0;
/// The preview column: 44 wide, 12 DIP from the spectrum, as tall as it is.
const PREVIEW_WIDTH: f32 = 44.0;
const PREVIEW_GAP: f32 = 12.0;
const PREVIEW_HEIGHT: f32 = 44.0;
/// `SelectionEllipsePanel`: 16 DIP, 48 DIP while pressed.
const SELECTION_SIZE: f32 = 16.0;
const PRESSED_SIZE: f32 = 48.0;
const SELECTION_STROKE: f32 = 2.0;
const SELECTION_OVERHANG: f32 = 2.0;
/// `ColorPickerSlider`'s band, track and thumb.
const SLIDER_HEIGHT: f32 = 32.0;
const TRACK_HEIGHT: f32 = 12.0;
const TRACK_RADIUS: f32 = 6.0;
const TRACK_TOP: f32 = (SLIDER_HEIGHT - TRACK_HEIGHT) / 2.0;
const VALUE_SLIDER_GAP: f32 = 6.0;
const ALPHA_SLIDER_GAP: f32 = 16.0;
const MORE_PANEL_GAP: f32 = 12.0;
const THUMB_SIZE: f32 = 18.0;
const THUMB_TOP: f32 = (SLIDER_HEIGHT - THUMB_SIZE) / 2.0;
const THUMB_OVERHANG: f32 = 2.0;
const THUMB_RADIUS: f32 = 10.0;
const THUMB_STROKE: f32 = 1.0;
const INNER_SIZE: f32 = 10.0;
const INNER_INSET: f32 = (THUMB_SIZE - INNER_SIZE) / 2.0;
/// `ColorHelpers.cpp`'s `CheckerSize`: 4 DIP checker squares.
const CHECKER_CELL: f32 = 4.0;
const FIELD_WIDTH: f32 = 120.0;
const HEX_WIDTH: f32 = 132.0;
const LABEL_GAP: f32 = 8.0;
const TEXT_ROW_TOP: f32 = 12.0;
const MORE_MIN_WIDTH: f32 = 120.0;
const MORE_HEIGHT: f32 = 32.0;
const MORE_GLYPH_GAP: f32 = 8.0;
const GLYPH_SIZE: f32 = 12.0;
/// The hue range is 0..=359 in WinUI's IDL (`MaxHue`).
const HUE_MAX: f32 = 359.0;

/// `ColorPickerSliderThumbBackground` and the outer border's fill:
/// `SliderOuterThumbBackground` is ControlFillColorDefault.
const THUMB_FILL: AdaptiveColor = AdaptiveColor::rgb(0xFFFFFF, 0x454545);
/// `SliderThumbBorderBrush`.
const THUMB_EDGE: AdaptiveColor = edge(shade(15.0 / 255.0), veil(24.0 / 255.0));
/// `SystemListLowColor`: the checker tint over the canvas.
const CHECKER_TINT: AdaptiveColor = edge(shade(0.10), veil(0.10));

/// The geometry of the spectrum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorSpectrumShape {
    /// The square hue-by-saturation box (WinUI's default).
    #[default]
    Box,
    /// The hue ring: saturation runs from the centre outwards.
    Ring,
}

/// What `fluent_color_picker` shows and how it behaves.
#[derive(Clone, Copy)]
pub struct ColorPickerSettings {
    /// `IsColorSpectrumVisible`.
    pub is_color_spectrum_visible: Prop<bool>,
    /// `IsColorPreviewVisible`.
    pub is_color_preview_visible: Prop<bool>,
    /// `IsColorSliderVisible`.
    pub is_color_slider_visible: Prop<bool>,
    /// `IsAlphaSliderVisible` (also needs `alpha_enabled`).
    pub is_alpha_slider_visible: Prop<bool>,
    /// `IsMoreButtonVisible`: hides the text-entry grid behind the button.
    pub is_more_button_visible: Prop<bool>,
    /// `IsColorChannelTextInputVisible`: the RGB/HSV choice and its fields.
    pub is_color_channel_text_input_visible: Prop<bool>,
    /// `IsAlphaTextInputVisible` (also needs `alpha_enabled`).
    pub is_alpha_text_input_visible: Prop<bool>,
    /// `IsHexInputVisible`.
    pub is_hex_input_visible: Prop<bool>,
    /// `IsAlphaEnabled`: shows the alpha slider and opacity field and makes
    /// the hex field eight digits (`#AARRGGBB`).
    pub alpha_enabled: Prop<bool>,
    /// `PreviousColor`: when set the preview shows it in its lower half.
    pub previous_color: Prop<Option<Rgba>>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
    /// `ColorSpectrumShape`.
    pub spectrum_shape: Prop<ColorSpectrumShape>,
}

impl Default for ColorPickerSettings {
    fn default() -> Self {
        Self {
            is_color_spectrum_visible: Prop::from(true),
            is_color_preview_visible: Prop::from(true),
            is_color_slider_visible: Prop::from(true),
            is_alpha_slider_visible: Prop::from(true),
            is_more_button_visible: Prop::from(false),
            is_color_channel_text_input_visible: Prop::from(true),
            is_alpha_text_input_visible: Prop::from(true),
            is_hex_input_visible: Prop::from(true),
            alpha_enabled: Prop::from(false),
            previous_color: Prop::from(None),
            disabled: Prop::from(false),
            spectrum_shape: Prop::from(ColorSpectrumShape::Box),
        }
    }
}

impl ColorPickerSettings {
    /// WinUI's defaults: everything visible but the More button, opaque
    /// colour only, spectrum in a box.
    pub fn new() -> Self {
        Self::default()
    }

    /// `IsColorSpectrumVisible`.
    pub fn is_color_spectrum_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.is_color_spectrum_visible = visible.into();
        self
    }

    /// `IsColorPreviewVisible`.
    pub fn is_color_preview_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.is_color_preview_visible = visible.into();
        self
    }

    /// `IsColorSliderVisible`.
    pub fn is_color_slider_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.is_color_slider_visible = visible.into();
        self
    }

    /// `IsAlphaSliderVisible`.
    pub fn is_alpha_slider_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.is_alpha_slider_visible = visible.into();
        self
    }

    /// `IsMoreButtonVisible`.
    pub fn is_more_button_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.is_more_button_visible = visible.into();
        self
    }

    /// `IsColorChannelTextInputVisible`.
    pub fn is_color_channel_text_input_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.is_color_channel_text_input_visible = visible.into();
        self
    }

    /// `IsAlphaTextInputVisible`.
    pub fn is_alpha_text_input_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.is_alpha_text_input_visible = visible.into();
        self
    }

    /// `IsHexInputVisible`.
    pub fn is_hex_input_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.is_hex_input_visible = visible.into();
        self
    }

    /// `IsAlphaEnabled`.
    pub fn alpha_enabled(mut self, enabled: impl Into<Prop<bool>>) -> Self {
        self.alpha_enabled = enabled.into();
        self
    }

    /// `PreviousColor`.
    pub fn previous_color(mut self, color: impl Into<Prop<Option<Rgba>>>) -> Self {
        self.previous_color = color.into();
        self
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// `ColorSpectrumShape`.
    pub fn spectrum_shape(mut self, shape: impl Into<Prop<ColorSpectrumShape>>) -> Self {
        self.spectrum_shape = shape.into();
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Representation {
    Rgb,
    Hsv,
}

/// Which text fields a colour change already wrote, so the field the user is
/// typing in keeps the text they typed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Skip {
    Nothing,
    Rgb,
    Hsv,
    Alpha,
    Hex,
}

/// 0..1 to 0..255, rounded like WinUI's `round(value * 255)`.
fn byte(value: f32) -> i32 {
    (value.clamp(0.0, 1.0) * 255.0).round() as i32
}

/// WinUI's `RgbToHsv`, in 0..1 channels and degrees of hue.
fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let chroma = max - min;
    let mut hue = 0.0f32;
    let saturation = if max <= 0.0 { 0.0 } else { chroma / max };
    if chroma > 0.0 {
        hue = if max == r {
            60.0 * (g - b) / chroma
        } else if max == g {
            120.0 + 60.0 * (b - r) / chroma
        } else {
            240.0 + 60.0 * (r - g) / chroma
        };
        if hue < 0.0 {
            hue += 360.0;
        }
    }
    (
        hue.clamp(0.0, HUE_MAX),
        saturation.clamp(0.0, 1.0),
        max.clamp(0.0, 1.0),
    )
}

/// WinUI's `HsvToRgb`: hue wraps, saturation and value clamp, the sextant
/// interpolates chroma the way `ColorConversion.cpp` does.
fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> (f32, f32, f32) {
    let mut h = hue % 360.0;
    if h < 0.0 {
        h += 360.0;
    }
    let s = saturation.clamp(0.0, 1.0);
    let v = value.clamp(0.0, 1.0);
    let chroma = s * v;
    let min = v - chroma;
    if chroma <= 0.0 {
        return (min, min, min);
    }
    let sextant = (h / 60.0).floor();
    let f = h / 60.0 - sextant;
    match sextant as i32 {
        0 => (min + chroma, min + chroma * f, min),
        1 => (min + chroma * (1.0 - f), min + chroma, min),
        2 => (min, min + chroma, min + chroma * f),
        3 => (min, min + chroma * (1.0 - f), min + chroma),
        4 => (min + chroma * f, min, min + chroma),
        _ => (min + chroma, min, min + chroma * (1.0 - f)),
    }
}

fn hsv_to_rgba(hue: f32, saturation: f32, value: f32, alpha: f32) -> Rgba {
    let (r, g, b) = hsv_to_rgb(hue, saturation, value);
    Rgba {
        r,
        g,
        b,
        a: alpha.clamp(0.0, 1.0),
    }
}

/// The HSV editing state the picker shows, including the last value the
/// caller confirmed. `shown` is not authority on its own: after a change
/// callback the picker reads `color` back and reconciles the two.
#[derive(Clone, Copy, PartialEq, Debug)]
struct ColorSnapshot {
    hue: f32,
    saturation: f32,
    value: f32,
    alpha: f32,
    shown: Rgba,
}

#[derive(Clone, Copy)]
struct ColorState {
    hue: Signal<f32>,
    saturation: Signal<f32>,
    value: Signal<f32>,
    alpha: Signal<f32>,
    shown: Signal<Rgba>,
    confirmed: Stored<ColorSnapshot>,
}

impl ColorState {
    fn new(initial: Rgba) -> Self {
        let (hue, saturation, value) = rgb_to_hsv(initial.r, initial.g, initial.b);
        let alpha = initial.a.clamp(0.0, 1.0);
        Self {
            hue: signal(hue),
            saturation: signal(saturation),
            value: signal(value),
            alpha: signal(alpha),
            shown: signal(initial),
            confirmed: stored(ColorSnapshot {
                hue,
                saturation,
                value,
                alpha,
                shown: initial,
            }),
        }
    }

    fn snapshot(&self) -> ColorSnapshot {
        ColorSnapshot {
            hue: self.hue.get_untracked(),
            saturation: self.saturation.get_untracked(),
            value: self.value.get_untracked(),
            alpha: self.alpha.get_untracked(),
            shown: self.shown.get_untracked(),
        }
    }

    fn remember(&self) {
        self.confirmed.replace(self.snapshot());
    }

    fn restore(&self, snapshot: ColorSnapshot) {
        self.hue.set(snapshot.hue);
        self.saturation.set(snapshot.saturation);
        self.value.set(snapshot.value);
        self.alpha.set(snapshot.alpha);
        self.shown.set(snapshot.shown);
        self.confirmed.replace(snapshot);
    }

    /// Adopt a colour chosen outside this picker. RGB cannot name a hue for
    /// grey or a saturation for black, so those remembered channels survive.
    fn adopt(&self, incoming: Rgba) {
        let (hue, saturation, value) = rgb_to_hsv(incoming.r, incoming.g, incoming.b);
        let current = self.snapshot();
        let hue = if saturation == 0.0 { current.hue } else { hue };
        let saturation = if value == 0.0 {
            current.saturation
        } else {
            saturation
        };
        self.hue.set(hue);
        self.saturation.set(saturation);
        self.value.set(value);
        self.alpha.set(incoming.a.clamp(0.0, 1.0));
        self.shown.set(incoming);
        self.remember();
    }

    /// Set the editing state from an RGB (or hex) edit without dropping the
    /// hue memory a grey value, or the saturation memory black, cannot carry.
    fn set_from_rgb(&self, next: Rgba) {
        let (hue, saturation, value) = rgb_to_hsv(next.r, next.g, next.b);
        let current = self.snapshot();
        let hue = if saturation == 0.0 { current.hue } else { hue };
        let saturation = if value == 0.0 {
            current.saturation
        } else {
            saturation
        };
        self.hue.set(hue);
        self.saturation.set(saturation);
        self.value.set(value);
        self.alpha.set(next.a.clamp(0.0, 1.0));
        self.shown.set(next);
    }

    /// After `change(proposed)`, make the caller's colour authoritative again.
    /// Returns whether the caller accepted the proposal unchanged. A declined
    /// proposal restores the whole confirmed HSV state; a corrected value is
    /// adopted as the new base. A write-back that arrives later reaches
    /// [`Self::adopt`] through the effect on `color`.
    fn reconcile(&self, proposed: Rgba, incoming: Rgba) -> bool {
        if incoming == proposed {
            self.remember();
            true
        } else {
            let confirmed = self.confirmed.get();
            if incoming == confirmed.shown {
                self.restore(confirmed);
            } else {
                self.adopt(incoming);
            }
            false
        }
    }
}

/// `ColorSpectrum.cpp`'s `SelectionEllipseShouldBeLight`: whether the
/// selection ellipse is drawn in white (light state) on this hue/saturation.
fn selection_is_light(hue: f32, saturation: f32) -> bool {
    let (r, g, b) = hsv_to_rgb(hue, saturation, 1.0);
    let linear = |channel: f32| {
        let scaled = channel * 255.0;
        if scaled <= 10.0 {
            scaled / 3294.0
        } else {
            (scaled / 269.0 + 0.0513).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) <= 0.5
}

/// The selection ellipse's stroke, then the focus ellipse's: the light state
/// is white-on-black, the dark state black-on-white.
fn selection_colors(hue: f32, saturation: f32) -> (AdaptiveColor, AdaptiveColor) {
    let white: AdaptiveColor = Hsla {
        h: 0.0,
        s: 0.0,
        l: 1.0,
        a: 1.0,
    }
    .into();
    let black: AdaptiveColor = Hsla {
        h: 0.0,
        s: 0.0,
        l: 0.0,
        a: 1.0,
    }
    .into();
    if selection_is_light(hue, saturation) {
        (white, black)
    } else {
        (black, white)
    }
}

/// WinUI's `RgbToHex` and `RgbaToHex` (`#AARRGGBB`).
fn hex_of(color: Rgba, alpha_enabled: bool) -> String {
    let r = byte(color.r);
    let g = byte(color.g);
    let b = byte(color.b);
    if alpha_enabled {
        format!("#{:02X}{r:02X}{g:02X}{b:02X}", byte(color.a))
    } else {
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

/// WinUI's `HexToRgba`: the digits after the hash, parsed whole, with alpha
/// read from the top byte only when alpha is enabled (a six-digit value then
/// has alpha zero, as in WinUI).
fn parse_hex(text: &str, alpha_enabled: bool) -> Option<Rgba> {
    let digits = text.strip_prefix('#')?;
    if digits.is_empty() || digits.len() > 8 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let alpha = if alpha_enabled {
        ((value >> 24) & 0xFF) as f32 / 255.0
    } else {
        1.0
    };
    Some(Rgba {
        r: ((value >> 16) & 0xFF) as f32 / 255.0,
        g: ((value >> 8) & 0xFF) as f32 / 255.0,
        b: (value & 0xFF) as f32 / 255.0,
        a: alpha,
    })
}

/// `TryParseInt` for the three-digit channel fields: digits only.
fn parse_number(text: &str) -> Option<u32> {
    if text.is_empty() || text.len() > 3 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok()
}

/// `IncrementColorChannel` with `shouldWrap`: wrap only from the boundary.
fn wrap_channel(current: f32, delta: f32, max: f32) -> f32 {
    let next = current + delta;
    if next < 0.0 {
        if current <= 0.0 { max } else { 0.0 }
    } else if next > max {
        if current >= max { 0.0 } else { max }
    } else {
        next
    }
}

fn hue_step(ctrl: bool) -> f32 {
    if ctrl { 30.0 } else { 1.0 }
}

fn unit_step(ctrl: bool) -> f32 {
    if ctrl { 0.1 } else { 0.01 }
}

/// `ColorPickerBorderBrush` is `ControlStrokeColorDefaultBrush`: a 6 % black
/// (7 % white) hairline drawn over the spectrum and the preview. The palette's
/// opaque `border` is the composite for fields on a page, so these two shapes
/// keep the translucent stroke WinUI paints over their fill.
fn picker_border(palette: Palette) -> AdaptiveColor {
    if palette.high_contrast {
        palette.ink
    } else {
        edge(shade(15.0 / 255.0), veil(18.0 / 255.0))
    }
}

fn gradient_style(gradients: Vec<Gradient>) -> Style {
    Style::default().with(
        StyleKey::BackgroundImage,
        PropertyValue::Gradients(gradients.into()),
    )
}

fn horizontal_gradient(from: Hsla, to: Hsla) -> Gradient {
    Gradient {
        kind: GradientKind::Linear { angle: deg(90.0) },
        stops: vec![
            ColorStop::from((from, percentage(0.0))),
            ColorStop::from((to, percentage(1.0))),
        ],
        repeating: false,
    }
}

/// The spectrum's two layers, top first: the box is a hue gradient with a
/// white veil fading in downwards; the ring is a conic hue sweep with a
/// white veil from the centre outwards. Both are drawn at full value.
fn spectrum_gradients(shape: ColorSpectrumShape) -> Vec<Gradient> {
    let white = Hsla {
        h: 0.0,
        s: 0.0,
        l: 1.0,
        a: 1.0,
    };
    let clear = Hsla {
        h: 0.0,
        s: 0.0,
        l: 1.0,
        a: 0.0,
    };
    match shape {
        ColorSpectrumShape::Box => {
            let hue_stops: Vec<ColorStop> = (0..=6)
                .map(|i| {
                    let t = i as f32 / 6.0;
                    ColorStop::from((
                        Hsla {
                            h: t,
                            s: 1.0,
                            l: 0.5,
                            a: 1.0,
                        },
                        percentage(t),
                    ))
                })
                .collect();
            vec![
                Gradient {
                    kind: GradientKind::Linear { angle: deg(180.0) },
                    stops: vec![
                        ColorStop::from((clear, percentage(0.0))),
                        ColorStop::from((white, percentage(1.0))),
                    ],
                    repeating: false,
                },
                Gradient {
                    kind: GradientKind::Linear { angle: deg(90.0) },
                    stops: hue_stops,
                    repeating: false,
                },
            ]
        }
        ColorSpectrumShape::Ring => {
            let hue_stops: Vec<ColorStop> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    ColorStop::from((
                        Hsla {
                            h: t,
                            s: 1.0,
                            l: 0.5,
                            a: 1.0,
                        },
                        percentage(t),
                    ))
                })
                .collect();
            vec![
                Gradient {
                    kind: GradientKind::Radial {
                        circle: true,
                        size: GradientSize::ClosestSide,
                        x: percentage(0.5),
                        y: percentage(0.5),
                    },
                    stops: vec![
                        ColorStop::from((white, percentage(0.0))),
                        ColorStop::from((clear, percentage(1.0))),
                    ],
                    repeating: false,
                },
                Gradient {
                    kind: GradientKind::Conic {
                        from: deg(90.0),
                        x: percentage(0.5),
                        y: percentage(0.5),
                    },
                    stops: hue_stops,
                    repeating: false,
                },
            ]
        }
    }
}

/// The 4 DIP checkerboard behind the preview and the alpha slider.
fn checkerboard(extent: Signal<Size<Points>>, tint: AdaptiveColor) -> CanvasView {
    canvas(move || {
        let extent = extent.get();
        let width = extent.width.0;
        let height = extent.height.0;
        let mut painter = Painter::new();
        let fill = color(tint);
        let cols = (width / CHECKER_CELL).ceil() as i32;
        let rows = (height / CHECKER_CELL).ceil() as i32;
        for row in 0..rows {
            for col in 0..cols {
                if (row + col) % 2 == 0 {
                    continue;
                }
                painter = painter.fill_color(fill).fill_rect(
                    col as f32 * CHECKER_CELL,
                    row as f32 * CHECKER_CELL,
                    CHECKER_CELL,
                    CHECKER_CELL,
                );
            }
        }
        painter
    })
    .absolute()
    .inset(px(0.0))
    .pointer_events(PointerEvents::None)
    .accessibility_elements_hidden(true)
    .on_layout(move |bounds: &Bounds<Points>| extent.set(bounds.size))
}

/// One ColorPickerSlider: a 32 DIP band with the caller's track behind and an
/// 18 DIP thumb (22 DIP painted, a 10 DIP dot inside) travelling its width.
fn picker_slider(
    palette: Palette,
    label: &'static str,
    value: Signal<f32>,
    disabled: Prop<bool>,
    track: View,
    change: Rc<dyn Fn(f32)>,
) -> View {
    let hit = element_ref();
    let finger = stored(None::<u32>);
    let length = signal(0.0f32);
    let over = signal(false);
    let held = signal(false);

    let travel = move || (length.get() - THUMB_SIZE).max(1.0);
    let offset = move || (value.get().clamp(0.0, 1.0) * travel()).clamp(0.0, travel());

    let apply = change;
    let begin = {
        let apply = apply.clone();
        move |x: f32| {
            apply(((x - THUMB_SIZE / 2.0) / travel()).clamp(0.0, 1.0));
        }
    };
    let nudge: Rc<dyn Fn(f32)> = {
        let apply = apply.clone();
        Rc::new(move |delta: f32| {
            apply((value.get_untracked() + delta).clamp(0.0, 1.0));
        })
    };

    let capture = [
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
    ]
    .map(|key| Keystroke {
        key,
        modifiers: Modifiers::default(),
    });

    let dot_color = move || {
        if disabled.get() {
            palette.disabled_text
        } else if held.get() {
            palette.ink
        } else if over.get() {
            palette.muted
        } else {
            palette.ink
        }
    };

    let thumb = view()
        .absolute()
        .left(px(0.0))
        .top(px(THUMB_TOP))
        .w(px(THUMB_SIZE))
        .h(px(THUMB_SIZE))
        .translate_x(move || px(offset()))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(
            view()
                .absolute()
                .inset(px(-THUMB_OVERHANG))
                .rounded(px(THUMB_RADIUS))
                .border(px(THUMB_STROKE))
                .border_color(THUMB_EDGE)
                .bg(THUMB_FILL)
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .child(
            view()
                .absolute()
                .left(px(INNER_INSET))
                .top(px(INNER_INSET))
                .w(px(INNER_SIZE))
                .h(px(INNER_SIZE))
                .rounded(px(INNER_SIZE / 2.0))
                .bg(dot_color)
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        );

    view()
        .element_ref(&hit)
        .relative()
        .w_full()
        .h(px(SLIDER_HEIGHT))
        .flex_none()
        .focusable(true)
        .role(AccessibilityRole::Adjustable)
        .disabled(disabled)
        .label(label)
        .accessibility_value(move || {
            Some(AccessibilityValue {
                min: Some(0.0),
                max: Some(100.0),
                now: Some(value.get() * 100.0),
                text: Some(format!("{}%", (value.get() * 100.0).round() as i32).into()),
            })
        })
        .accessibility_actions(vec![
            AccessibilityActionDef {
                name: "increment".into(),
                label: None,
            },
            AccessibilityActionDef {
                name: "decrement".into(),
                label: None,
            },
        ])
        .on_accessibility_action({
            let nudge = nudge.clone();
            move |name: &str| match name {
                "increment" => nudge(0.01),
                "decrement" => nudge(-0.01),
                _ => {}
            }
        })
        .capture_keys(KeyCapture::keys(capture))
        .on_key_down({
            let nudge = nudge.clone();
            move |event: &KeyEvent| {
                if disabled.get_untracked() || event.modifiers.alt || event.modifiers.cmd {
                    return;
                }
                let step = if event.modifiers.ctrl { 0.1 } else { 0.01 };
                match event.key.as_ref() {
                    "ArrowRight" | "ArrowUp" => nudge(step),
                    "ArrowLeft" | "ArrowDown" => nudge(-step),
                    "PageUp" => nudge(0.1),
                    "PageDown" => nudge(-0.1),
                    "Home" => nudge(-1.0),
                    "End" => nudge(1.0),
                    _ => {}
                }
            }
        })
        .on_mouse_enter(move |_: &MouseEvent| over.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            over.set(false);
            held.set(false);
        })
        .on_touch(move |event: &TouchEvent| {
            for point in event.points.iter().filter(|point| point.changed) {
                let ours = finger.get() == Some(point.id);
                match event.phase {
                    TouchPhase::Start
                        if !ours && finger.get().is_none() && !disabled.get_untracked() =>
                    {
                        finger.replace(Some(point.id));
                        held.set(true);
                        hit.focus();
                        begin(point.location.x.0);
                    }
                    TouchPhase::Move if ours => begin(point.location.x.0),
                    TouchPhase::End if ours => {
                        finger.replace(None);
                        held.set(false);
                        begin(point.location.x.0);
                    }
                    TouchPhase::Cancel if ours => {
                        finger.replace(None);
                        held.set(false);
                    }
                    _ => {}
                }
            }
        })
        .on_layout(move |bounds: &Bounds<Points>| length.set(bounds.size.width.0))
        .focus_visible(move |style| focus(style, palette))
        .child(track)
        .child(thumb)
}

fn channel_box(
    label: &'static str,
    text: Signal<String>,
    max_length: u32,
    disabled: Prop<bool>,
    change: Rc<dyn Fn(SharedString)>,
) -> View {
    view().w(px(FIELD_WIDTH)).flex_none().child(fluent_text_box(
        None::<SharedString>,
        text,
        TextBoxSettings::new()
            .max_length(max_length)
            .disabled(disabled)
            .min_width(FIELD_WIDTH)
            .accessibility_label(SharedString::from(label)),
        move |next| change(next),
    ))
}

fn channel_row(palette: Palette, disabled: Prop<bool>, label: &'static str, field: View) -> View {
    view()
        .flex_row()
        .w_full()
        .items_center()
        .gap(px(LABEL_GAP))
        .mt(px(TEXT_ROW_TOP))
        .child(field)
        .child(text(label).text_size(px(14.0)).text_color(move || {
            if disabled.get() {
                palette.disabled_text
            } else {
                palette.ink
            }
        }))
}

/// WinUI's `ColorPicker`.
///
/// `color` is the colour shown; `change` receives the next one whenever the
/// spectrum, a slider, a text field or the automation actions move it. The
/// caller owns the value: one signal can drive the picker and whatever the
/// colour paints. `color` accepts an alpha channel; whether alpha is offered
/// to the user is `settings.alpha_enabled`.
///
/// The layout, the default visibility of every part, the spectrum's box and
/// ring shapes and the RGB/HSV/hex text entry follow WinUI's ColorPicker.
pub fn fluent_color_picker(
    color: impl Into<Prop<Rgba>>,
    settings: ColorPickerSettings,
    change: impl Fn(Rgba) + 'static,
) -> View {
    let theme = FluentTheme::current();
    let palette = theme.palette;
    let color: Prop<Rgba> = color.into();
    let change: Rc<dyn Fn(Rgba)> = Rc::new(change);

    let state = ColorState::new(color.get_untracked());
    let ColorState {
        hue,
        saturation,
        value,
        alpha,
        shown,
        ..
    } = state;

    let red_text = signal(String::new());
    let green_text = signal(String::new());
    let blue_text = signal(String::new());
    let hue_text = signal(String::new());
    let saturation_text = signal(String::new());
    let value_text = signal(String::new());
    let alpha_text = signal(String::new());
    let hex_text = signal(String::new());

    let representation = signal(Representation::Rgb);
    let opened = signal(false);

    let sync: Rc<dyn Fn(Skip)> = Rc::new(move |skip| {
        let c = shown.get_untracked();
        if skip != Skip::Rgb {
            red_text.set(byte(c.r).to_string());
            green_text.set(byte(c.g).to_string());
            blue_text.set(byte(c.b).to_string());
        }
        if skip != Skip::Hsv {
            hue_text.set(format!(
                "{}",
                (hue.get_untracked().round() as i32).clamp(0, HUE_MAX as i32)
            ));
            saturation_text.set(format!(
                "{}",
                (saturation.get_untracked() * 100.0).round() as i32
            ));
            value_text.set(format!(
                "{}",
                (value.get_untracked() * 100.0).round() as i32
            ));
        }
        if skip != Skip::Alpha {
            alpha_text.set(format!(
                "{}%",
                (alpha.get_untracked() * 100.0).round() as i32
            ));
        }
        if skip != Skip::Hex {
            hex_text.set(hex_of(c, settings.alpha_enabled.get_untracked()));
        }
    });
    sync(Skip::Nothing);

    let emit: Rc<dyn Fn(Skip)> = {
        let sync = sync.clone();
        let change = change.clone();
        Rc::new(move |skip| {
            let c = hsv_to_rgba(
                hue.get_untracked(),
                saturation.get_untracked(),
                value.get_untracked(),
                alpha.get_untracked(),
            );
            shown.set(c);
            change(c);
            // The caller has answered by now unless it will write back later:
            // accept its value, restore the confirmed state, or adopt its fix.
            let accepted = state.reconcile(c, color.get_untracked());
            sync(if accepted { skip } else { Skip::Nothing });
        })
    };

    {
        let sync = sync.clone();
        effect(move || {
            let incoming = color.get();
            if incoming != shown.get_untracked() {
                state.adopt(incoming);
                sync(Skip::Nothing);
            }
        });
    }
    {
        effect(move || {
            let enabled = settings.alpha_enabled.get();
            hex_text.set(hex_of(shown.get_untracked(), enabled));
        });
    }

    // ---- text field handlers ----

    let apply_rgb: Rc<dyn Fn(f32, f32, f32)> = {
        let sync = sync.clone();
        let change = change.clone();
        Rc::new(move |r, g, b| {
            let c = Rgba {
                r,
                g,
                b,
                a: alpha.get_untracked(),
            };
            state.set_from_rgb(c);
            change(c);
            let accepted = state.reconcile(c, color.get_untracked());
            sync(if accepted { Skip::Rgb } else { Skip::Nothing });
        })
    };

    let red_change: Rc<dyn Fn(SharedString)> = {
        let apply = apply_rgb.clone();
        Rc::new(move |next| {
            red_text.set(next.to_string());
            if let Some(r) = parse_number(&next)
                && r <= 255
            {
                let c = shown.get_untracked();
                apply(r as f32 / 255.0, c.g, c.b);
            }
        })
    };
    let green_change: Rc<dyn Fn(SharedString)> = {
        let apply = apply_rgb.clone();
        Rc::new(move |next| {
            green_text.set(next.to_string());
            if let Some(g) = parse_number(&next)
                && g <= 255
            {
                let c = shown.get_untracked();
                apply(c.r, g as f32 / 255.0, c.b);
            }
        })
    };
    let blue_change: Rc<dyn Fn(SharedString)> = {
        let apply = apply_rgb.clone();
        Rc::new(move |next| {
            blue_text.set(next.to_string());
            if let Some(b) = parse_number(&next)
                && b <= 255
            {
                let c = shown.get_untracked();
                apply(c.r, c.g, b as f32 / 255.0);
            }
        })
    };

    let hue_change: Rc<dyn Fn(SharedString)> = {
        let emit = emit.clone();
        Rc::new(move |next| {
            hue_text.set(next.to_string());
            if let Some(h) = parse_number(&next)
                && h <= HUE_MAX as u32
            {
                hue.set(h as f32);
                emit(Skip::Hsv);
            }
        })
    };
    let saturation_change: Rc<dyn Fn(SharedString)> = {
        let emit = emit.clone();
        Rc::new(move |next| {
            saturation_text.set(next.to_string());
            if let Some(v) = parse_number(&next)
                && v <= 100
            {
                saturation.set(v as f32 / 100.0);
                emit(Skip::Hsv);
            }
        })
    };
    let value_change: Rc<dyn Fn(SharedString)> = {
        let emit = emit.clone();
        Rc::new(move |next| {
            value_text.set(next.to_string());
            if let Some(v) = parse_number(&next)
                && v <= 100
            {
                value.set(v as f32 / 100.0);
                emit(Skip::Hsv);
            }
        })
    };
    let alpha_change: Rc<dyn Fn(SharedString)> = {
        let emit = emit.clone();
        Rc::new(move |next| {
            alpha_text.set(next.to_string());
            let digits = next.strip_suffix('%').unwrap_or(next.as_str());
            if let Some(v) = parse_number(digits)
                && v <= 100
            {
                alpha.set(v as f32 / 100.0);
                emit(Skip::Alpha);
            }
        })
    };
    let hex_change: Rc<dyn Fn(SharedString)> = {
        let sync = sync.clone();
        let change = change.clone();
        Rc::new(move |next| {
            let raw = next.to_string();
            let text = if raw.starts_with('#') {
                raw
            } else {
                format!("#{raw}")
            };
            hex_text.set(text.clone());
            let enabled = settings.alpha_enabled.get_untracked();
            if let Some(c) = parse_hex(&text, enabled) {
                state.set_from_rgb(c);
                change(c);
                let accepted = state.reconcile(c, color.get_untracked());
                sync(if accepted { Skip::Hex } else { Skip::Nothing });
            }
        })
    };

    // ---- spectrum ----

    let row_width = signal(0.0f32);
    let spectrum_size = signal(0.0f32);
    let side = move || {
        let row = row_width.get();
        let reserve = if settings.is_color_spectrum_visible.get()
            && settings.is_color_preview_visible.get()
        {
            PREVIEW_WIDTH + PREVIEW_GAP
        } else {
            0.0
        };
        (row - reserve).clamp(SPECTRUM_MIN, SPECTRUM_MAX)
    };

    let spectrum_hit = element_ref();
    let spectrum_finger = stored(None::<u32>);
    let spectrum_hovered = signal(false);
    let spectrum_held = signal(false);

    let corner = move || {
        if settings.spectrum_shape.get() == ColorSpectrumShape::Ring {
            px(side() / 2.0)
        } else {
            px(SPECTRUM_RADIUS)
        }
    };

    let set_from_point = {
        let emit = emit.clone();
        move |x: f32, y: f32| {
            let s = spectrum_size.get_untracked();
            if s <= 0.0 {
                return;
            }
            match settings.spectrum_shape.get_untracked() {
                ColorSpectrumShape::Box => {
                    hue.set((x / s).clamp(0.0, 1.0) * HUE_MAX);
                    saturation.set((1.0 - y / s).clamp(0.0, 1.0));
                }
                ColorSpectrumShape::Ring => {
                    let centre = s / 2.0;
                    let dx = x - centre;
                    let dy = y - centre;
                    let mut theta = dy.atan2(dx);
                    if theta < 0.0 {
                        theta += std::f32::consts::TAU;
                    }
                    hue.set(theta / std::f32::consts::TAU * HUE_MAX);
                    saturation.set(((dx * dx + dy * dy).sqrt() / centre).clamp(0.0, 1.0));
                }
            }
            emit(Skip::Nothing);
        }
    };

    let selection_center = move || -> (f32, f32) {
        let s = spectrum_size.get();
        let h = hue.get();
        let sat = saturation.get();
        match settings.spectrum_shape.get() {
            ColorSpectrumShape::Box => (h / HUE_MAX * s, (1.0 - sat) * s),
            ColorSpectrumShape::Ring => {
                let theta = h / HUE_MAX * std::f32::consts::TAU;
                let radius = sat * s / 2.0;
                (
                    s / 2.0 + radius * theta.cos(),
                    s / 2.0 + radius * theta.sin(),
                )
            }
        }
    };
    let panel_size = move || {
        if spectrum_held.get() {
            PRESSED_SIZE
        } else {
            SELECTION_SIZE
        }
    };
    let selection_left = move || {
        let (x, _) = selection_center();
        x - panel_size() / 2.0
    };
    let selection_top = move || {
        let (_, y) = selection_center();
        y - panel_size() / 2.0
    };
    let selection_stroke = move || selection_colors(hue.get(), saturation.get()).0;
    let focus_stroke = move || selection_colors(hue.get(), saturation.get()).1;

    let spectrum_capture = [Key::Left, Key::Right, Key::Up, Key::Down].map(|key| Keystroke {
        key,
        modifiers: Modifiers::default(),
    });

    let selection = view()
        .absolute()
        .left(move || px(selection_left()))
        .top(move || px(selection_top()))
        .w(move || px(panel_size()))
        .h(move || px(panel_size()))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .rounded_full()
                .border(px(SELECTION_STROKE))
                .border_color(selection_stroke)
                .opacity(move || {
                    if spectrum_hovered.get() && !spectrum_held.get() {
                        0.8_f32
                    } else {
                        1.0_f32
                    }
                }),
        )
        .child(
            view()
                .absolute()
                .left(px(-SELECTION_OVERHANG))
                .top(px(-SELECTION_OVERHANG))
                .right(px(-SELECTION_OVERHANG))
                .bottom(px(-SELECTION_OVERHANG))
                .rounded_full()
                .border(px(SELECTION_STROKE))
                .border_color(focus_stroke)
                .opacity(0.0)
                .app_class("group-focus-visible:opacity-100"),
        );

    let spectrum_view = view()
        .element_ref(&spectrum_hit)
        .relative()
        .flex_none()
        .w(move || px(side()))
        .h(move || px(side()))
        .rounded(corner)
        .overflow_hidden()
        .state_inline_style(move || {
            gradient_style(spectrum_gradients(settings.spectrum_shape.get()))
        })
        .focusable(true)
        .role(AccessibilityRole::Adjustable)
        .label("Color spectrum")
        .disabled(settings.disabled)
        .accessibility_value(move || {
            Some(AccessibilityValue {
                min: Some(0.0),
                max: Some(HUE_MAX),
                now: Some(hue.get()),
                text: Some(
                    format!(
                        "Hue {}, Saturation {}%, Value {}%",
                        hue.get().round() as i32,
                        (saturation.get() * 100.0).round() as i32,
                        (value.get() * 100.0).round() as i32,
                    )
                    .into(),
                ),
            })
        })
        .capture_keys(KeyCapture::keys(spectrum_capture))
        .on_key_down({
            let emit = emit.clone();
            move |event: &KeyEvent| {
                if settings.disabled.get_untracked() {
                    return;
                }
                let ctrl = event.modifiers.ctrl;
                match event.key.as_ref() {
                    "ArrowLeft" => {
                        hue.set(wrap_channel(hue.get_untracked(), -hue_step(ctrl), HUE_MAX));
                    }
                    "ArrowRight" => {
                        hue.set(wrap_channel(hue.get_untracked(), hue_step(ctrl), HUE_MAX));
                    }
                    "ArrowUp" => {
                        saturation.set(wrap_channel(
                            saturation.get_untracked(),
                            unit_step(ctrl),
                            1.0,
                        ));
                    }
                    "ArrowDown" => {
                        saturation.set(wrap_channel(
                            saturation.get_untracked(),
                            -unit_step(ctrl),
                            1.0,
                        ));
                    }
                    _ => return,
                }
                emit(Skip::Nothing);
            }
        })
        .on_mouse_enter(move |_: &MouseEvent| spectrum_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| spectrum_hovered.set(false))
        .on_touch(move |event: &TouchEvent| {
            for point in event.points.iter().filter(|point| point.changed) {
                let ours = spectrum_finger.get() == Some(point.id);
                match event.phase {
                    TouchPhase::Start
                        if !ours
                            && spectrum_finger.get().is_none()
                            && !settings.disabled.get_untracked() =>
                    {
                        spectrum_finger.replace(Some(point.id));
                        spectrum_held.set(true);
                        spectrum_hit.focus();
                        set_from_point(point.location.x.0, point.location.y.0);
                    }
                    TouchPhase::Move if ours => {
                        set_from_point(point.location.x.0, point.location.y.0);
                    }
                    TouchPhase::End if ours => {
                        spectrum_finger.replace(None);
                        spectrum_held.set(false);
                        set_from_point(point.location.x.0, point.location.y.0);
                    }
                    TouchPhase::Cancel if ours => {
                        spectrum_finger.replace(None);
                        spectrum_held.set(false);
                    }
                    _ => {}
                }
            }
        })
        .on_layout(move |bounds: &Bounds<Points>| spectrum_size.set(bounds.size.width.0))
        .child(selection)
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .rounded(corner)
                .border(px(SPECTRUM_BORDER))
                .border_color(move || picker_border(palette))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        );

    // ---- preview ----

    let preview_extent = signal(size(px(0.0), px(0.0)));
    let preview_height = move || {
        if settings.is_color_spectrum_visible.get() {
            side()
        } else {
            PREVIEW_HEIGHT
        }
    };
    let preview_half = move || preview_height() / 2.0;
    let has_previous = move || settings.previous_color.get().is_some();
    let previous_color = move || {
        settings
            .previous_color
            .get()
            .map(|c| c.to_hsla())
            .unwrap_or(Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: 0.0,
            })
    };

    let preview = view()
        .relative()
        .flex_none()
        .rounded(px(SPECTRUM_RADIUS))
        .overflow_hidden()
        .h(move || px(preview_height()))
        .style_when(
            move || settings.is_color_spectrum_visible.get(),
            |style| style.w(px(PREVIEW_WIDTH)).ml(px(PREVIEW_GAP)),
        )
        .style_when(
            move || !settings.is_color_spectrum_visible.get(),
            |style| style.w_full(),
        )
        .style_when(
            move || !settings.is_color_preview_visible.get(),
            |style| style.hidden(),
        )
        .child(checkerboard(preview_extent, CHECKER_TINT))
        .child(
            view()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .top(px(0.0))
                .bottom(move || px(if has_previous() { preview_half() } else { 0.0 }))
                .bg(move || shown.get().to_hsla())
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .child(
            view()
                .absolute()
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(0.0))
                .top(move || px(preview_half()))
                .bg(previous_color)
                .style_when(move || !has_previous(), |style| style.hidden())
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .rounded(px(SPECTRUM_RADIUS))
                .border(px(SPECTRUM_BORDER))
                .border_color(move || picker_border(palette))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        );

    let spectrum_row = view()
        .flex_row()
        .w_full()
        .items_start()
        .mb(px(SPECTRUM_ROW_GAP))
        .on_layout(move |bounds: &Bounds<Points>| row_width.set(bounds.size.width.0))
        .child(spectrum_view.style_when(
            move || !settings.is_color_spectrum_visible.get(),
            |style| style.hidden(),
        ))
        .child(preview);

    // ---- value slider ----

    let value_track = view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .top(px(TRACK_TOP))
        .h(px(TRACK_HEIGHT))
        .rounded(px(TRACK_RADIUS))
        .state_inline_style(move || {
            let start = hsv_to_rgba(hue.get(), saturation.get(), 0.0, 1.0).to_hsla();
            let end = hsv_to_rgba(hue.get(), saturation.get(), 1.0, 1.0).to_hsla();
            gradient_style(vec![horizontal_gradient(start, end)])
        });
    let value_slider_change: Rc<dyn Fn(f32)> = {
        let emit = emit.clone();
        Rc::new(move |fraction: f32| {
            value.set(fraction.clamp(0.0, 1.0));
            emit(Skip::Nothing);
        })
    };
    let value_row = view()
        .w_full()
        .mb(px(VALUE_SLIDER_GAP))
        .style_when(
            move || !settings.is_color_slider_visible.get(),
            |style| style.hidden(),
        )
        .child(picker_slider(
            palette,
            "Value",
            value,
            settings.disabled,
            value_track,
            value_slider_change,
        ));

    // ---- alpha slider ----

    let alpha_extent = signal(size(px(0.0), px(0.0)));
    let alpha_track = view()
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .top(px(TRACK_TOP))
        .h(px(TRACK_HEIGHT))
        .rounded(px(TRACK_RADIUS))
        .overflow_hidden()
        .child(checkerboard(alpha_extent, CHECKER_TINT))
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .state_inline_style(move || {
                    let start =
                        hsv_to_rgba(hue.get(), saturation.get(), value.get(), 0.0).to_hsla();
                    let end = hsv_to_rgba(hue.get(), saturation.get(), value.get(), 1.0).to_hsla();
                    gradient_style(vec![horizontal_gradient(start, end)])
                }),
        );
    let alpha_slider_change: Rc<dyn Fn(f32)> = {
        let emit = emit.clone();
        Rc::new(move |fraction: f32| {
            alpha.set(fraction.clamp(0.0, 1.0));
            emit(Skip::Nothing);
        })
    };
    let alpha_row = view()
        .w_full()
        .mb(px(ALPHA_SLIDER_GAP))
        .style_when(
            move || !(settings.alpha_enabled.get() && settings.is_alpha_slider_visible.get()),
            |style| style.hidden(),
        )
        .child(picker_slider(
            palette,
            "Opacity",
            alpha,
            settings.disabled,
            alpha_track,
            alpha_slider_change,
        ));

    // ---- text entry grid ----

    let text_entry_ref = element_ref();
    let channel_visible = move || settings.is_color_channel_text_input_visible.get();
    let hex_visible = move || settings.is_hex_input_visible.get();
    let alpha_text_visible =
        move || settings.alpha_enabled.get() && settings.is_alpha_text_input_visible.get();

    let rep_value: Prop<Option<SharedString>> = Prop::bind(move || {
        Some(SharedString::from(match representation.get() {
            Representation::Rgb => "RGB",
            Representation::Hsv => "HSV",
        }))
    });
    let representation_combo = combo_box_field(
        "Color representation",
        "RGB",
        vec![SelectItem::new("RGB", "RGB"), SelectItem::new("HSV", "HSV")],
        rep_value,
        settings.disabled,
        move |choice: SharedString| {
            representation.set(if choice.as_str() == "HSV" {
                Representation::Hsv
            } else {
                Representation::Rgb
            });
        },
    );
    let combo_wrapper = view()
        .w(px(FIELD_WIDTH))
        .flex_none()
        .style_when(move || !channel_visible(), |style| style.hidden())
        .child(representation_combo);

    let hex_box = fluent_text_box(
        None::<SharedString>,
        hex_text,
        TextBoxSettings::new()
            .max_length(Prop::bind(
                move || {
                    if settings.alpha_enabled.get() { 9 } else { 7 }
                },
            ))
            .disabled(settings.disabled)
            .min_width(HEX_WIDTH)
            .accessibility_label(SharedString::from("Hex")),
        move |next| hex_change(next),
    );
    let hex_wrapper = view()
        .w(px(HEX_WIDTH))
        .flex_none()
        .style_when(move || !hex_visible(), |style| style.hidden())
        .child(hex_box);

    let top_row = view()
        .flex_row()
        .w_full()
        .items_start()
        .child(combo_wrapper)
        .child(
            view()
                .flex_grow(1.0)
                .style_when(move || !channel_visible(), |style| style.hidden()),
        )
        .child(hex_wrapper);

    let rgb_panel = view()
        .flex_col()
        .w_full()
        .style_when(
            move || !channel_visible() || representation.get() != Representation::Rgb,
            |style| style.hidden(),
        )
        .child(channel_row(
            palette,
            settings.disabled,
            "Red",
            channel_box("Red", red_text, 3, settings.disabled, red_change),
        ))
        .child(channel_row(
            palette,
            settings.disabled,
            "Green",
            channel_box("Green", green_text, 3, settings.disabled, green_change),
        ))
        .child(channel_row(
            palette,
            settings.disabled,
            "Blue",
            channel_box("Blue", blue_text, 3, settings.disabled, blue_change),
        ));
    let hsv_panel = view()
        .flex_col()
        .w_full()
        .style_when(
            move || !channel_visible() || representation.get() != Representation::Hsv,
            |style| style.hidden(),
        )
        .child(channel_row(
            palette,
            settings.disabled,
            "Hue",
            channel_box("Hue", hue_text, 3, settings.disabled, hue_change),
        ))
        .child(channel_row(
            palette,
            settings.disabled,
            "Saturation",
            channel_box(
                "Saturation",
                saturation_text,
                3,
                settings.disabled,
                saturation_change,
            ),
        ))
        .child(channel_row(
            palette,
            settings.disabled,
            "Value",
            channel_box("Value", value_text, 3, settings.disabled, value_change),
        ));
    let alpha_text_row = channel_row(
        palette,
        settings.disabled,
        "Opacity",
        channel_box("Opacity", alpha_text, 4, settings.disabled, alpha_change),
    )
    .style_when(move || !alpha_text_visible(), |style| style.hidden());

    let text_grid = view()
        .element_ref(&text_entry_ref)
        .flex_col()
        .w_full()
        .style_when(
            move || settings.is_more_button_visible.get() && !opened.get(),
            |style| style.hidden(),
        )
        .child(top_row)
        .child(rgb_panel)
        .child(hsv_panel)
        .child(alpha_text_row);

    {
        let sync = sync.clone();
        text_entry_ref.on_focus_out(move || sync(Skip::Nothing));
    }

    // ---- More button ----

    let more_hovered = signal(false);
    let more_pressed = signal(false);
    let more_pending = stored(None::<Key>);
    let more_foreground = move || {
        if settings.disabled.get() {
            palette.disabled_text
        } else if more_pressed.get() {
            palette.ink_tertiary
        } else if more_hovered.get() {
            palette.muted
        } else {
            palette.ink
        }
    };
    let glyph_view = move |up: bool| -> View {
        let (name, fallback) = if up {
            ("chevron_up", "↑")
        } else {
            ("chevron_down", "↓")
        };
        match fluent_glyph(name) {
            Some(image) => {
                view().child(svg(image).size(px(GLYPH_SIZE)).text_color(more_foreground))
            }
            None => view().child(
                text(fallback)
                    .text_size(px(GLYPH_SIZE))
                    .text_color(more_foreground),
            ),
        }
    };
    let glyph_up = glyph_view(true).style_when(move || !opened.get(), |style| style.hidden());
    let glyph_down = glyph_view(false).style_when(move || opened.get(), |style| style.hidden());
    let more_button = view()
        .flex_row()
        .items_center()
        .justify_end()
        .min_w(px(MORE_MIN_WIDTH))
        .h(px(MORE_HEIGHT))
        .flex_none()
        .focusable(true)
        .role(AccessibilityRole::Button)
        .label(move || SharedString::from(if opened.get() { "Less" } else { "More" }))
        .disabled(settings.disabled)
        .focus_visible(move |style| focus(style, palette))
        .capture_keys(KeyCapture::keys(button_activation_keys()))
        .on_key_down(move |event: &KeyEvent| {
            if settings.disabled.get_untracked() {
                return;
            }
            if event.default_prevented
                && let Some(key) = activation_key(event)
            {
                more_pending.replace(Some(key));
            }
        })
        .on_key_up(move |event: &KeyEvent| {
            if settings.disabled.get_untracked() {
                more_pending.replace(None);
                return;
            }
            if let Some(key) = activation_key(event)
                && more_pending.get() == Some(key)
            {
                more_pending.replace(None);
                opened.set(!opened.get());
            }
        })
        .on_blur(move || {
            more_pending.replace(None);
        })
        .on_mouse_enter(move |_: &MouseEvent| more_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            more_hovered.set(false);
            more_pressed.set(false);
        })
        .on_press_down(move |_: &PressEvent| more_pressed.set(true))
        .on_press_up(move |_: &PressEvent| more_pressed.set(false))
        .on_press(move |_: &PressEvent| {
            if !settings.disabled.get_untracked() {
                opened.set(!opened.get());
            }
        })
        .child(
            text(move || SharedString::from(if opened.get() { "Less" } else { "More" }))
                .text_size(px(14.0))
                .text_color(more_foreground),
        )
        .child(
            view()
                .ml(px(MORE_GLYPH_GAP))
                .flex_none()
                .child(glyph_up)
                .child(glyph_down),
        );

    let more_panel = view()
        .flex_col()
        .w_full()
        .mb(px(MORE_PANEL_GAP))
        .child(
            view()
                .flex_row()
                .w_full()
                .justify_end()
                .style_when(
                    move || !settings.is_more_button_visible.get(),
                    |style| style.hidden(),
                )
                .child(more_button),
        )
        .child(text_grid);

    view()
        .flex_col()
        .w_full()
        .min_w(px(MIN_WIDTH))
        .max_w(px(MAX_WIDTH))
        .py(px(PADDING_V))
        .child(spectrum_row)
        .child(value_row)
        .child(alpha_row)
        .child(more_panel)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_near(actual: f32, expected: f32, what: &str) {
        assert!(
            (actual - expected).abs() < 0.001,
            "{what}: {actual} is not {expected}"
        );
    }

    #[test]
    fn rgb_to_hsv_matches_winui_sextants() {
        let (h, s, v) = rgb_to_hsv(1.0, 0.0, 0.0);
        assert_near(h, 0.0, "red hue");
        assert_near(s, 1.0, "red saturation");
        assert_near(v, 1.0, "red value");
        assert_near(rgb_to_hsv(0.0, 1.0, 0.0).0, 120.0, "green hue");
        assert_near(rgb_to_hsv(0.0, 0.0, 1.0).0, 240.0, "blue hue");
        assert_near(rgb_to_hsv(1.0, 1.0, 0.0).0, 60.0, "yellow hue");
        let (h, s, v) = rgb_to_hsv(0.5, 0.5, 0.5);
        assert_near(h, 0.0, "grey hue");
        assert_near(s, 0.0, "grey saturation");
        assert_near(v, 0.5, "grey value");
    }

    #[test]
    fn hsv_to_rgb_matches_winui_sextants() {
        let (r, g, b) = hsv_to_rgb(0.0, 1.0, 1.0);
        assert_near(r, 1.0, "red r");
        assert_near(g, 0.0, "red g");
        assert_near(b, 0.0, "red b");
        let (r, g, b) = hsv_to_rgb(60.0, 1.0, 1.0);
        assert_near(r, 1.0, "yellow r");
        assert_near(g, 1.0, "yellow g");
        assert_near(b, 0.0, "yellow b");
        let (r, g, b) = hsv_to_rgb(180.0, 1.0, 1.0);
        assert_near(r, 0.0, "cyan r");
        assert_near(g, 1.0, "cyan g");
        assert_near(b, 1.0, "cyan b");
        let (r, g, b) = hsv_to_rgb(300.0, 1.0, 1.0);
        assert_near(r, 1.0, "magenta r");
        assert_near(g, 0.0, "magenta g");
        assert_near(b, 1.0, "magenta b");
    }

    #[test]
    fn hsv_round_trips_through_rgb() {
        for (h, s, v) in [(0.0, 1.0, 1.0), (37.0, 0.6, 0.8), (200.0, 0.25, 0.5)] {
            let (r, g, b) = hsv_to_rgb(h, s, v);
            let (h2, s2, v2) = rgb_to_hsv(r, g, b);
            assert_near(h2, h, "hue");
            assert_near(s2, s, "saturation");
            assert_near(v2, v, "value");
        }
    }

    #[test]
    fn hex_uses_argb_when_alpha_is_enabled() {
        let white = Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        assert_eq!(hex_of(white, false), "#FFFFFF");
        assert_eq!(hex_of(white, true), "#FFFFFFFF");
        let half = Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 128.0 / 255.0,
        };
        assert_eq!(hex_of(half, true), "#80FF0000");
    }

    #[test]
    fn hex_parsing_follows_winui() {
        let c = parse_hex("#FF0000", false).unwrap();
        assert_near(c.r, 1.0, "red");
        assert_near(c.a, 1.0, "opaque when alpha is off");
        let c = parse_hex("#80FF0000", true).unwrap();
        assert_near(c.a, 128.0 / 255.0, "alpha from the top byte");
        assert_near(c.r, 1.0, "red from the next byte");
        assert_near(c.g, 0.0, "green");
        assert_near(c.b, 0.0, "blue");
        // A six-digit value with alpha enabled has alpha zero, as in WinUI.
        assert_near(parse_hex("#FFFFFF", true).unwrap().a, 0.0, "six digits");
        assert!(parse_hex("#", true).is_none());
        assert!(parse_hex("#GGGGGG", true).is_none());
        assert!(parse_hex("FF0000", true).is_none());
    }

    #[test]
    fn numbers_are_whole_digit_runs() {
        assert_eq!(parse_number("255"), Some(255));
        assert_eq!(parse_number("0"), Some(0));
        assert_eq!(parse_number(""), None);
        assert_eq!(parse_number("12a"), None);
        assert_eq!(parse_number("1234"), None);
        assert_eq!(parse_number("-1"), None);
    }

    #[test]
    fn spectrum_keyboard_wraps_only_from_the_boundary() {
        assert_near(wrap_channel(0.0, -1.0, HUE_MAX), HUE_MAX, "wrap below zero");
        assert_near(wrap_channel(0.5, -1.0, HUE_MAX), 0.0, "clamp below zero");
        assert_near(
            wrap_channel(HUE_MAX, 1.0, HUE_MAX),
            0.0,
            "wrap past the end",
        );
        assert_near(
            wrap_channel(HUE_MAX - 0.5, 1.0, HUE_MAX),
            HUE_MAX,
            "clamp at the end",
        );
    }

    #[test]
    fn selection_contrast_follows_luminance() {
        assert!(
            selection_is_light(240.0, 1.0),
            "blue is dark: light ellipse"
        );
        assert!(
            !selection_is_light(60.0, 1.0),
            "yellow is light: dark ellipse"
        );
        assert!(
            !selection_is_light(0.0, 0.0),
            "white is light: dark ellipse"
        );
    }

    fn rgba(r: f32, g: f32, b: f32, a: f32) -> Rgba {
        Rgba { r, g, b, a }
    }

    #[test]
    fn rejected_write_back_restores_the_confirmed_color_and_edit_base() {
        use nsh_core::element::Runtime;

        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let external = signal(rgba(1.0, 0.0, 0.0, 1.0));
        let state = ColorState::new(external.get_untracked());

        // Pick blue on the spectrum, but the caller declines the change.
        state.hue.set(240.0);
        state.saturation.set(1.0);
        state.value.set(1.0);
        let proposed = hsv_to_rgba(
            state.hue.get_untracked(),
            state.saturation.get_untracked(),
            state.value.get_untracked(),
            state.alpha.get_untracked(),
        );
        state.shown.set(proposed);
        assert!(!state.reconcile(proposed, external.get_untracked()));

        let restored = state.snapshot();
        assert_eq!(restored.shown, rgba(1.0, 0.0, 0.0, 1.0));
        assert_near(restored.hue, 0.0, "restored hue");
        assert_near(restored.saturation, 1.0, "restored saturation");
        assert_near(restored.value, 1.0, "restored value");
        assert_eq!(state.confirmed.get(), restored);

        // The next edit starts from the caller's red, not from rejected blue.
        state.value.set(0.5);
        let next = hsv_to_rgba(
            state.hue.get_untracked(),
            state.saturation.get_untracked(),
            state.value.get_untracked(),
            state.alpha.get_untracked(),
        );
        assert_near(next.r, 0.5, "next red channel");
        assert_near(next.g, 0.0, "next green channel");
        assert_near(next.b, 0.0, "next blue channel");
    }

    #[test]
    fn external_correction_is_adopted_as_the_new_edit_base() {
        use nsh_core::element::Runtime;

        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let external = signal(rgba(1.0, 0.0, 0.0, 1.0));
        let state = ColorState::new(external.get_untracked());

        state.hue.set(240.0);
        state.saturation.set(1.0);
        state.value.set(1.0);
        let proposed = hsv_to_rgba(
            state.hue.get_untracked(),
            state.saturation.get_untracked(),
            state.value.get_untracked(),
            state.alpha.get_untracked(),
        );
        state.shown.set(proposed);

        // The caller answers blue with green instead.
        let corrected = rgba(0.0, 1.0, 0.0, 1.0);
        external.set(corrected);
        assert!(!state.reconcile(proposed, external.get_untracked()));
        assert_eq!(state.shown.get_untracked(), corrected);
        assert_near(state.hue.get_untracked(), 120.0, "corrected hue");
        assert_near(
            state.saturation.get_untracked(),
            1.0,
            "corrected saturation",
        );
        assert_near(state.value.get_untracked(), 1.0, "corrected value");

        // Later edits build on the corrected green.
        state.value.set(0.5);
        let next = hsv_to_rgba(
            state.hue.get_untracked(),
            state.saturation.get_untracked(),
            state.value.get_untracked(),
            state.alpha.get_untracked(),
        );
        assert_near(next.r, 0.0, "next red channel");
        assert_near(next.g, 0.5, "next green channel");
        assert_near(next.b, 0.0, "next blue channel");
    }

    #[test]
    fn delayed_write_back_is_adopted_by_the_color_effect() {
        use nsh_core::element::Runtime;

        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let external = signal(rgba(1.0, 0.0, 0.0, 1.0));
        let state = ColorState::new(external.get_untracked());
        let shown = state.shown;
        effect(move || {
            let incoming = external.get();
            if incoming != shown.get_untracked() {
                state.adopt(incoming);
            }
        });

        state.hue.set(240.0);
        state.saturation.set(1.0);
        state.value.set(1.0);
        let proposed = hsv_to_rgba(240.0, 1.0, 1.0, 1.0);
        state.shown.set(proposed);
        assert!(!state.reconcile(proposed, external.get_untracked()));
        assert_eq!(state.shown.get_untracked(), rgba(1.0, 0.0, 0.0, 1.0));

        // The caller writes the accepted colour back after its answer was read.
        external.set(proposed);
        assert_eq!(state.shown.get_untracked(), proposed);
        assert_near(state.hue.get_untracked(), 240.0, "written-back hue");
        assert_near(
            state.saturation.get_untracked(),
            1.0,
            "written-back saturation",
        );
        assert_near(state.value.get_untracked(), 1.0, "written-back value");
        assert_eq!(state.confirmed.get().shown, proposed);
    }

    #[test]
    fn gray_and_black_keep_remembered_hsv_channels() {
        use nsh_core::element::Runtime;

        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let state = ColorState::new(rgba(1.0, 0.0, 0.0, 1.0));

        state.hue.set(210.0);
        state.saturation.set(0.6);
        state.value.set(0.5);
        let colored = hsv_to_rgba(210.0, 0.6, 0.5, 1.0);
        state.shown.set(colored);
        assert!(state.reconcile(colored, colored));

        // An RGB/hex edit to grey cannot name a hue; the remembered one stays.
        let grey = rgba(0.5, 0.5, 0.5, 1.0);
        state.set_from_rgb(grey);
        assert_near(state.hue.get_untracked(), 210.0, "hue through grey");
        assert_near(state.saturation.get_untracked(), 0.0, "grey saturation");
        state.shown.set(grey);
        assert!(state.reconcile(grey, grey));

        // Going back to full saturation restores the same hue family.
        state.saturation.set(0.6);
        let back = hsv_to_rgba(
            state.hue.get_untracked(),
            state.saturation.get_untracked(),
            state.value.get_untracked(),
            state.alpha.get_untracked(),
        );
        assert_near(back.r, colored.r, "red after grey");
        assert_near(back.g, colored.g, "green after grey");
        assert_near(back.b, colored.b, "blue after grey");

        // An RGB/hex edit to black keeps the saturation memory too.
        state.set_from_rgb(rgba(0.0, 0.0, 0.0, 1.0));
        assert_near(state.hue.get_untracked(), 210.0, "hue through black");
        assert_near(
            state.saturation.get_untracked(),
            0.6,
            "saturation through black",
        );
        assert_near(state.value.get_untracked(), 0.0, "black value");

        // An external correction to grey keeps the hue memory.
        state.adopt(rgba(0.5, 0.5, 0.5, 1.0));
        assert_near(state.hue.get_untracked(), 210.0, "hue through adopted grey");
        assert_near(
            state.saturation.get_untracked(),
            0.0,
            "adopted grey saturation",
        );
    }
}
