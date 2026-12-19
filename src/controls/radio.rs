//! Controlled radio options and WinUI marks. Stock groups use `group_layout`;
//! custom groups keep NSH's native navigation.

mod group_layout;

use std::rc::Rc;

use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use super::interaction::focus;
use crate::theme::{FluentTheme, Palette, edge, shade, veil};

/// Groups radios without taking ownership of their selected value.
/// Custom layouts use NSH's native navigation. For WinUI arrow-key behavior,
/// use [`fluent_radio_buttons`] or [`fluent_radio_buttons_row`].
///
/// ```no_run
/// use fluent_nsh::controls::{RadioOption, fluent_radio, fluent_radio_group};
/// use nsh_core::prelude::*;
///
/// let compact = signal(false);
/// let comfortable = Prop::bind(move || !compact.get());
/// let options: [RadioOption; 2] = [
///     fluent_radio("Compact", compact, false, move || compact.set(true)),
///     fluent_radio("Comfortable", comfortable, false, move || compact.set(false)),
/// ];
/// let group = fluent_radio_group("Density", view().flex_row().children(options));
/// ```
pub fn fluent_radio_group(label: &'static str, children: impl IntoElement) -> impl IntoElement {
    nsh_base::radio_group()
        .accessibility_label(label)
        .child(children)
}

/// WinUI's `RadioButtons` container: a header over one column of options,
/// `RadioButtonsRowSpacing` apart. The header names the group too, as WinUI's
/// `HeaderContentPresenter` does, so assistive technology reads both.
pub fn fluent_radio_buttons(
    header: &'static str,
    options: impl IntoIterator<Item = RadioOption>,
) -> impl IntoElement {
    radio_buttons(header, false, options)
}

/// The `MaxColumns="3"` arrangement WinUI Gallery uses for its colour options:
/// options in a row, `RadioButtonsColumnSpacing` apart, under the same header.
pub fn fluent_radio_buttons_row(
    header: &'static str,
    options: impl IntoIterator<Item = RadioOption>,
) -> impl IntoElement {
    radio_buttons(header, true, options)
}

fn radio_buttons(
    header: &'static str,
    row: bool,
    options: impl IntoIterator<Item = RadioOption>,
) -> impl IntoElement {
    let palette = FluentTheme::current().palette;
    let list = group_layout::options(header, row, options);
    let mut group = view().flex_col().items_start();
    if !header.is_empty() {
        group = group.child(
            view()
                .mb(px(HEADER_GAP))
                .child(text(header).text_size(px(14.0)).text_color(palette.ink)),
        );
    }
    group.child(list)
}

/// A native radio and its controlled state, used by the Fluent group layouts.
/// It can also be used directly as a child element.
pub struct RadioOption {
    label: &'static str,
    theme: FluentTheme,
    checked: Prop<bool>,
    disabled: Prop<bool>,
    select: Rc<dyn Fn()>,
}

impl IntoElement for RadioOption {
    fn into_element(self) -> nsh_core::element::AnyElement {
        let Self {
            label,
            theme,
            checked,
            disabled,
            select,
        } = self;
        radio_style(nsh_base::radio(), theme)
            .focus_visible(move |s| focus(s, theme.palette))
            .accessibility_label(label)
            .checked(checked)
            .disabled(disabled)
            .on_change(move |checked: &bool| {
                if *checked {
                    select();
                }
            })
            .child(indicator(theme.palette, theme, checked, disabled))
            .child(radio_label(label, theme.palette, disabled))
            .into_element()
    }
}

/// A default-size radio option. Use it inside a Fluent radio group for arrow-key
/// navigation. The callback proposes the selection; the caller owns it.
pub fn fluent_radio(
    label: &'static str,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    select: impl Fn() + 'static,
) -> RadioOption {
    RadioOption {
        label,
        theme: FluentTheme::current(),
        checked: checked.into(),
        disabled: disabled.into(),
        select: Rc::new(select),
    }
}

fn radio_style<T: Styled>(element: T, theme: FluentTheme) -> T {
    let palette = theme.palette;
    // The mark and label start 6 DIP down; the label is 8 DIP past the mark.
    element
        .min_h(px(MIN_HEIGHT))
        .min_w(px(MIN_WIDTH))
        .max_w(relative(1.0))
        .self_start()
        .flex_row()
        .items_start()
        .gap(px(LABEL_GAP))
        .pt(px(MARK_OFFSET_Y))
        .px(px(0.0))
        .bg(if palette.high_contrast {
            palette.surface
        } else {
            AdaptiveColor::TRANSPARENT
        })
        .rounded(px(4.0))
        .group_named(GROUP)
}

fn radio_label(label: &'static str, palette: Palette, disabled: Prop<bool>) -> View {
    view().min_w(px(0.0)).flex_shrink(1.0).child(
        text(label)
            .text_size(px(14.0))
            .text_color(move || label_ink(palette, disabled.get()))
            .accessibility_elements_hidden(true),
    )
}

/// `RadioButtonSize`: the mark's ring, and its cell in the template's two
/// column grid.
const MARK_SIZE: f32 = 20.0;
/// `RadioButtonMinWidth`.
const MIN_WIDTH: f32 = 120.0;
/// `RadioButtonMinHeight`: the mark cell's height, which keeps a single line
/// option on the 32 DIP row.
const MIN_HEIGHT: f32 = 32.0;
/// `RadioButtonPadding` down: the template's `8,6,0,0` places the mark and the
/// label 6 DIP below the row's top.
const MARK_OFFSET_Y: f32 = 6.0;
/// `RadioButtonPadding` left: the label starts 8 DIP right of the 20 DIP mark.
const LABEL_GAP: f32 = 8.0;
/// `RadioButtonsTopHeaderMargin`: the group header's bottom margin.
const HEADER_GAP: f32 = 8.0;
/// `RadioButtonsRowSpacing`: the default one-column group's row gap.
const ROW_GAP: f32 = 8.0;
/// `RadioButtonsColumnSpacing`: the gap between the Gallery's three columns.
const COLUMN_GAP: f32 = 7.0;
/// The state group the mark listens to for hover and press.
const GROUP: &str = "fluent-radio";
/// `RadioButtonCheckGlyphSize`.
const GLYPH_SIZE: f32 = 12.0;
/// `RadioButtonCheckGlyphPointerOverSize`.
const GLYPH_HOVER: f32 = 14.0;
/// `RadioButtonCheckGlyphPressedOverSize`.
const GLYPH_PRESSED: f32 = 10.0;
/// `ControlNormalAnimationDuration` drives the glyph, in milliseconds.
const NORMAL_MS: f32 = 250.0;
/// `ControlFastAnimationDuration` grows `PressedCheckGlyph` from 4 to 10 DIP.
const FAST_MS: f32 = 167.0;
/// `PressedCheckGlyph`'s width and height in the template.
const PRESSED_DOT_SIZE: f32 = 10.0;
/// `PressedCheckGlyph`'s resting width and height, before the press grows it.
const PRESSED_DOT_REST: f32 = 4.0;
/// `ControlFastOutSlowInKeySpline`, the cubic Bézier both glyph animations use.
const NORMAL_EASE: (f32, f32, f32, f32) = (0.0, 0.0, 0.0, 1.0);

/// The pointer's place in WinUI's `CombinedStates`, modulo checked and
/// disabled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Pointer {
    Rest,
    Hover,
    Pressed,
}

/// The ring's fill and stroke, and the check glyph's ink, for one combination.
#[derive(Clone, Copy)]
struct Skin {
    fill: AdaptiveColor,
    stroke: AdaptiveColor,
    glyph: AdaptiveColor,
}

/// The mark: a bordered ring and the check glyph inside it. The ring swaps
/// between the unchecked and checked skins; the glyph is hidden while the
/// option is not selected and scales under the pointer.
fn indicator(
    palette: Palette,
    theme: FluentTheme,
    checked: Prop<bool>,
    disabled: Prop<bool>,
) -> impl IntoElement {
    let ring = move |style: StyleRefinement| {
        let (checked, disabled) = (checked.get(), disabled.get());
        pointer_styles(style, disabled, |style, pointer| {
            let skin = skin(palette, checked, pointer, disabled);
            style.bg(skin.fill).border_color(skin.stroke)
        })
    };
    let glyph = move |style: StyleRefinement| {
        glyph_style(style, palette, theme, checked.get(), disabled.get())
    };
    let pressed_dot = move |style: StyleRefinement| {
        pressed_dot_style(style, palette, theme, checked.get(), disabled.get())
    };
    view()
        .size(px(MARK_SIZE))
        .flex_shrink_0()
        .relative()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .child(
            view()
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .size(px(MARK_SIZE))
                .rounded_full()
                .border_1()
                .style_with(ring),
        )
        .child(
            view()
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .size(px(MARK_SIZE))
                .items_center()
                .justify_center()
                .child(
                    view()
                        .size(px(GLYPH_SIZE))
                        .rounded_full()
                        .border_1()
                        .style_with(glyph)
                        .opacity(move || f32::from(checked.get())),
                ),
        )
        .child(
            view()
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .size(px(MARK_SIZE))
                .items_center()
                .justify_center()
                .child(
                    view()
                        .size(px(PRESSED_DOT_SIZE))
                        .rounded_full()
                        .border_1()
                        .style_with(pressed_dot),
                ),
        )
}

/// The label's ink: `TextFillColorPrimary`, or `TextFillColorDisabled`.
fn label_ink(palette: Palette, disabled: bool) -> AdaptiveColor {
    match (palette.high_contrast, disabled) {
        (true, true) => palette.disabled_text,
        (false, true) => edge(shade(92.0 / 255.0), veil(93.0 / 255.0)),
        _ => palette.ink,
    }
}

/// Rebuild the complete style, including group variants, when the app's value
/// or disabled flag changes. Static group closures would freeze them at mount;
/// a disabled mark must not take the group's hover or press style.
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

/// `RadioButtonCheckGlyphSize` is the rest size; the pointer grows it to 14 and
/// a press shrinks it to 10, both with `ControlNormalAnimationDuration` on
/// `ControlFastOutSlowInKeySpline`. A disabled option rests at the hover size,
/// as WinUI's `Disabled` visual state does.
///
/// WinUI strokes the glyph with `CircleElevationBorderBrush`; a 1 DIP inset of
/// the disc's own fill stands in for that gradient, which also puts the visible
/// white at 10/12/8 DIP instead of the element's 12/14/10.
fn glyph_style(
    style: StyleRefinement,
    palette: Palette,
    theme: FluentTheme,
    checked: bool,
    disabled: bool,
) -> StyleRefinement {
    let (x1, y1, x2, y2) = NORMAL_EASE;
    let duration = if theme.reduced_motion() {
        0.0
    } else {
        NORMAL_MS
    };
    let paint = move |style: StyleRefinement, pointer: Pointer| {
        let skin = skin(palette, checked, pointer, disabled);
        style.bg(skin.glyph).border_color(skin.fill)
    };
    let style = style
        .transition_transform()
        .duration(duration)
        .ease_bezier(x1, y1, x2, y2);
    let style = pointer_styles(style, disabled, paint);
    if disabled {
        style.scale(GLYPH_HOVER / GLYPH_SIZE)
    } else {
        style
            .scale(1.0)
            .group_hover_named(GROUP, |s| s.scale(GLYPH_HOVER / GLYPH_SIZE))
            .group_active_named(GROUP, |s| s.scale(GLYPH_PRESSED / GLYPH_SIZE))
    }
}

/// `PressedCheckGlyph`: the template's separate 4 DIP border that the Pressed
/// state fades in and grows to 10 DIP on `ControlFastAnimationDuration`. WinUI
/// shows it for an unchecked option too, which is why a pressed ring has a white
/// dot even though the check glyph stays hidden. Its
/// `CircleElevationBorderBrush` border is approximated by a 1 DIP border in the
/// ring's pressed fill colour, leaving an 8 DIP visible dot.
fn pressed_dot_style(
    style: StyleRefinement,
    palette: Palette,
    theme: FluentTheme,
    checked: bool,
    disabled: bool,
) -> StyleRefinement {
    let (x1, y1, x2, y2) = NORMAL_EASE;
    let duration = if theme.reduced_motion() { 0.0 } else { FAST_MS };
    let ink = if palette.high_contrast {
        palette.accent_fill_hover
    } else {
        palette.on_accent
    };
    let edge = skin(palette, checked, Pointer::Pressed, disabled).fill;
    let rest = PRESSED_DOT_REST / PRESSED_DOT_SIZE;
    let style = style
        .bg(ink)
        .border_color(edge)
        .transition_transform()
        .duration(duration)
        .ease_bezier(x1, y1, x2, y2);
    if shows_pressed_dot(checked, disabled) {
        style
            .opacity(0.0)
            .scale(rest)
            .group_active_named(GROUP, |s| s.opacity(1.0).scale(1.0))
    } else {
        style.opacity(0.0).scale(rest)
    }
}

/// `CheckStates.Checked` zeroes `PressedCheckGlyph`'s opacity, so a selected
/// option keeps only its own dot: the press dot would otherwise draw a second
/// disc over it and its border would cut a ring through the white centre.
fn shows_pressed_dot(checked: bool, disabled: bool) -> bool {
    !checked && !disabled
}

/// `RadioButton_themeresources.xaml` composes the ring from semantic brushes:
/// `ControlStrongStrokeColorDefault` and `ControlAltFillColorSecondary` at
/// rest, the Tertiary and Quarternary fills under the pointer, and
/// `AccentFillColorDefault` (Secondary, Tertiary) once selected.
fn skin(palette: Palette, checked: bool, pointer: Pointer, disabled: bool) -> Skin {
    use Pointer::{Hover, Pressed, Rest};

    if palette.high_contrast {
        // The shared contrast tokens resolve to the system brushes.
        // WinUI's HighContrast dictionary, token by token: ButtonFace, ButtonText,
        // Highlight, HighlightText, Window and GrayText. The checked ring inverts
        // the glyph so the pair stays legible: HighlightText inside, Highlight on
        // the dot.
        let (face, button_text) = (palette.control_fill, palette.accent_fill_hover);
        let (highlight, highlight_text) = (palette.action, palette.action_text);
        let (window, gray) = (palette.surface, palette.disabled_text);
        return match (checked, disabled, pointer) {
            (true, true, _) => Skin {
                fill: window,
                stroke: gray,
                glyph: gray,
            },
            (false, true, _) => Skin {
                fill: window,
                stroke: gray,
                glyph: gray,
            },
            (true, false, Rest) => Skin {
                fill: highlight_text,
                stroke: highlight,
                glyph: highlight,
            },
            (true, false, Hover) => Skin {
                fill: face,
                stroke: button_text,
                glyph: button_text,
            },
            (true, false, Pressed) => Skin {
                fill: face,
                stroke: face,
                glyph: button_text,
            },
            (false, false, Rest) => Skin {
                fill: face,
                stroke: button_text,
                glyph: button_text,
            },
            (false, false, Hover) => Skin {
                fill: highlight_text,
                stroke: highlight,
                glyph: button_text,
            },
            (false, false, Pressed) => Skin {
                fill: highlight_text,
                stroke: highlight_text,
                glyph: button_text,
            },
        };
    }

    let (strong, strong_disabled) = strong_strokes();
    let (fill, stroke) = if disabled {
        if checked {
            // `RadioButtonOuterEllipseCheckedStrokeDisabled` and `…FillDisabled`
            // are both `AccentFillColorDisabled`.
            (palette.accent_fill_disabled, palette.accent_fill_disabled)
        } else {
            (AdaptiveColor::TRANSPARENT, strong_disabled)
        }
    } else if checked {
        let fill = match pointer {
            Rest => palette.accent_fill,
            Hover => palette.accent_fill_hover,
            Pressed => palette.accent_fill_pressed,
        };
        (fill, fill)
    } else {
        let fill = match pointer {
            Rest => edge(shade(6.0 / 255.0), shade(25.0 / 255.0)),
            Hover => edge(shade(15.0 / 255.0), veil(11.0 / 255.0)),
            Pressed => edge(shade(24.0 / 255.0), veil(18.0 / 255.0)),
        };
        let stroke = if pointer == Pressed {
            strong_disabled
        } else {
            strong
        };
        (fill, stroke)
    };
    Skin {
        fill,
        stroke,
        glyph: if disabled {
            palette.on_accent_disabled
        } else {
            palette.on_accent
        },
    }
}

/// `ControlStrongStrokeColorDefault` and its disabled pair, in WinUI's
/// light and dark values as the shared theme composes them.
fn strong_strokes() -> (AdaptiveColor, AdaptiveColor) {
    (
        edge(shade(114.0 / 255.0), veil(139.0 / 255.0)),
        edge(shade(55.0 / 255.0), veil(40.0 / 255.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light() -> Palette {
        Palette::STANDARD
    }

    fn high_contrast() -> Palette {
        FluentTheme::system().with_high_contrast_preview().palette()
    }

    #[test]
    fn the_mark_geometry_matches_the_template() {
        assert_eq!(MARK_SIZE, 20.0);
        assert_eq!(MIN_WIDTH, 120.0);
        assert_eq!(MIN_HEIGHT, 32.0);
        assert_eq!(MARK_OFFSET_Y, 6.0);
        assert_eq!(LABEL_GAP, 8.0);
        assert_eq!(HEADER_GAP, 8.0);
        assert_eq!(ROW_GAP, 8.0);
        assert_eq!(COLUMN_GAP, 7.0);
    }

    #[test]
    fn the_glyph_scales_are_the_template_sizes() {
        assert_eq!(GLYPH_SIZE, 12.0);
        assert_eq!(GLYPH_HOVER / GLYPH_SIZE, 14.0 / 12.0);
        assert_eq!(GLYPH_PRESSED / GLYPH_SIZE, 10.0 / 12.0);
        assert_eq!(NORMAL_MS, 250.0);
        assert_eq!(NORMAL_EASE, (0.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn the_pressed_glyph_starts_small_and_grows_on_the_fast_duration() {
        assert_eq!(PRESSED_DOT_SIZE, 10.0);
        assert_eq!(PRESSED_DOT_REST, 4.0);
        assert_eq!(FAST_MS, 167.0);
        assert_eq!(PRESSED_DOT_REST / PRESSED_DOT_SIZE, 0.4);
    }

    #[test]
    fn only_an_unchecked_enabled_option_shows_the_press_dot() {
        assert!(shows_pressed_dot(false, false));
        assert!(!shows_pressed_dot(true, false));
        assert!(!shows_pressed_dot(false, true));
        assert!(!shows_pressed_dot(true, true));
    }

    #[test]
    fn an_unchecked_ring_rests_on_the_secondary_fill() {
        let skin = skin(light(), false, Pointer::Rest, false);
        assert_eq!(skin.fill.light, shade(6.0 / 255.0));
        assert_eq!(skin.fill.dark, shade(25.0 / 255.0));
        assert_eq!(skin.stroke.light, shade(114.0 / 255.0));
        assert_eq!(skin.stroke.dark, veil(139.0 / 255.0));
        assert_eq!(skin.glyph, light().on_accent);
    }

    #[test]
    fn the_unchecked_ring_darkens_under_the_pointer() {
        let hover = skin(light(), false, Pointer::Hover, false);
        assert_eq!(hover.fill.light, shade(15.0 / 255.0));
        assert_eq!(hover.fill.dark, veil(11.0 / 255.0));
        assert_eq!(
            hover.stroke,
            skin(light(), false, Pointer::Rest, false).stroke
        );

        let pressed = skin(light(), false, Pointer::Pressed, false);
        assert_eq!(pressed.fill.light, shade(24.0 / 255.0));
        assert_eq!(pressed.fill.dark, veil(18.0 / 255.0));
        // A press drops the ring to `ControlStrongStrokeColorDisabled`.
        assert_eq!(pressed.stroke.light, shade(55.0 / 255.0));
        assert_eq!(pressed.stroke.dark, veil(40.0 / 255.0));
    }

    #[test]
    fn a_checked_ring_takes_the_accent_fill_in_every_pointer_state() {
        for pointer in [Pointer::Rest, Pointer::Hover, Pointer::Pressed] {
            let skin = skin(light(), true, pointer, false);
            assert_eq!(skin.fill, skin.stroke);
        }
        assert_eq!(
            skin(light(), true, Pointer::Rest, false).fill,
            light().accent_fill
        );
        assert_eq!(
            skin(light(), true, Pointer::Hover, false).fill,
            light().accent_fill_hover
        );
        assert_eq!(
            skin(light(), true, Pointer::Pressed, false).fill,
            light().accent_fill_pressed
        );
    }

    #[test]
    fn a_disabled_ring_keeps_the_disabled_stroke_and_loses_the_fill() {
        let unchecked = skin(light(), false, Pointer::Hover, true);
        assert_eq!(unchecked.fill, AdaptiveColor::TRANSPARENT);
        assert_eq!(unchecked.stroke.light, shade(55.0 / 255.0));
        assert_eq!(unchecked.stroke.dark, veil(40.0 / 255.0));

        let checked = skin(light(), true, Pointer::Pressed, true);
        // Both `…CheckedStrokeDisabled` and `…CheckedFillDisabled` are the
        // disabled accent, so a disabled selection stays one flat disc.
        assert_eq!(checked.fill, light().accent_fill_disabled);
        assert_eq!(checked.stroke, light().accent_fill_disabled);
        assert_eq!(checked.glyph, light().on_accent_disabled);
    }

    #[test]
    fn the_high_contrast_ring_uses_the_highlight_and_button_face() {
        let palette = high_contrast();
        let rest = skin(palette, false, Pointer::Rest, false);
        assert_eq!(rest.fill, palette.control_fill);
        assert_eq!(rest.stroke, palette.accent_fill_hover);

        // `…CheckedFill` is `HighlightText`, so the ring keeps `Highlight` on
        // both the stroke and the dot.
        let checked = skin(palette, true, Pointer::Rest, false);
        assert_eq!(checked.fill, palette.action_text);
        assert_eq!(checked.stroke, palette.action);
        assert_eq!(checked.glyph, palette.action);

        let checked_disabled = skin(palette, true, Pointer::Rest, true);
        assert_eq!(checked_disabled.fill, palette.surface);
        assert_eq!(checked_disabled.stroke, palette.disabled_text);

        let disabled = skin(palette, false, Pointer::Rest, true);
        assert_eq!(disabled.fill, palette.surface);
        assert_eq!(disabled.stroke, palette.disabled_text);
    }

    #[test]
    fn the_label_uses_the_primary_and_disabled_text_fills() {
        assert_eq!(label_ink(light(), false), light().ink);
        let disabled = label_ink(light(), true);
        assert_eq!(disabled.light, shade(92.0 / 255.0));
        assert_eq!(disabled.dark, veil(93.0 / 255.0));
        assert_eq!(
            label_ink(high_contrast(), true),
            high_contrast().disabled_text
        );
    }
}
