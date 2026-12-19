//! Controlled ToggleButton visuals and native toggle builders.

use std::rc::Rc;

use nsh_core::{keymap::Key, prelude::*};

use super::super::{CLEAR, interaction::focus, toggle_input::toggle_keyboard};
use super::{
    BUTTON_RADIUS, FILL_TRANSITION_MS, TOGGLE_EDGE_BOTTOM, TOGGLE_EDGE_TOP, button_padding,
    button_text,
};
use crate::theme::{FluentTheme, Palette};

const TOGGLE_GROUP: &str = "fluent-toggle-button";

/// The two looks a toggle button switches between. WinUI's toggle button is the
/// standard button while it is off and the accent button while it is on, so the
/// fields restate [`super::button_shell`]'s `Default` and `Accent` colours as data.
#[derive(Clone, Copy)]
struct ToggleLook {
    resting: AdaptiveColor,
    hover: AdaptiveColor,
    pressed: AdaptiveColor,
    disabled_fill: AdaptiveColor,
    ink: AdaptiveColor,
    ink_hover: AdaptiveColor,
    ink_pressed: AdaptiveColor,
    disabled_ink: AdaptiveColor,
    soft: AdaptiveColor,
    top: AdaptiveColor,
    bottom: AdaptiveColor,
    hover_edge: AdaptiveColor,
    pressed_edge: AdaptiveColor,
    disabled_edge: AdaptiveColor,
}

fn toggle_look(palette: &Palette, accent: bool) -> ToggleLook {
    let hc = palette.high_contrast;
    if accent {
        ToggleLook {
            resting: palette.accent_fill,
            hover: palette.accent_fill_hover,
            pressed: if hc {
                palette.action_text
            } else {
                palette.accent_fill_pressed
            },
            disabled_fill: palette.accent_fill_disabled,
            ink: palette.on_accent,
            // CheckedPointerOver uses ButtonText for the fill and stroke,
            // and ButtonFace for the foreground.
            ink_hover: if hc {
                palette.control_fill
            } else {
                palette.on_accent
            },
            ink_pressed: palette.on_accent_pressed,
            disabled_ink: palette.on_accent_disabled,
            soft: if hc { CLEAR } else { Palette::ACCENT_EDGE },
            top: if hc { CLEAR } else { Palette::ACCENT_EDGE },
            bottom: if hc {
                CLEAR
            } else {
                Palette::ACCENT_EDGE_STRONG
            },
            hover_edge: if hc {
                palette.accent_fill_hover
            } else {
                Palette::ACCENT_EDGE
            },
            pressed_edge: if hc { palette.action_text } else { CLEAR },
            disabled_edge: CLEAR,
        }
    } else {
        ToggleLook {
            resting: palette.control_fill,
            hover: palette.control_fill_hover,
            pressed: palette.control_fill_pressed,
            disabled_fill: palette.control_fill_disabled,
            ink: if hc {
                palette.accent_fill_hover
            } else {
                palette.ink
            },
            ink_hover: if hc { palette.action } else { palette.ink },
            ink_pressed: if hc { palette.action } else { palette.muted },
            disabled_ink: palette.disabled_text,
            soft: if hc { CLEAR } else { Palette::CONTROL_EDGE },
            top: if hc { CLEAR } else { TOGGLE_EDGE_TOP },
            bottom: if hc { CLEAR } else { TOGGLE_EDGE_BOTTOM },
            hover_edge: if hc {
                palette.action
            } else {
                Palette::CONTROL_EDGE
            },
            pressed_edge: if hc {
                palette.action_text
            } else {
                Palette::CONTROL_EDGE
            },
            disabled_edge: if hc { CLEAR } else { Palette::CONTROL_EDGE },
        }
    }
}

fn toggle_field(
    checked: Prop<bool>,
    on: ToggleLook,
    off: ToggleLook,
    pick: impl Fn(&ToggleLook) -> AdaptiveColor,
) -> impl Fn() -> AdaptiveColor {
    move || pick(if checked.get() { &on } else { &off })
}

// NSH 0.7.2 has named hover/active builders but no named disabled builder.
// Resolve these classes from the native root, whose disabled state also
// includes the surrounding ToggleGroup or Toolbar.
fn toggle_disabled_color(property: &str, color: AdaptiveColor) -> String {
    format!(
        "group-disabled/{TOGGLE_GROUP}:{property}-[{}]! dark:group-disabled/{TOGGLE_GROUP}:{property}-[{}]!",
        color.light.to_hex(),
        color.dark.to_hex(),
    )
}

// WinUI's toggle button is the standard button while it is off and the accent
// button while it is on: same 1 DIP stroke, same radius, same 83 ms fill
// transition. The native toggle reports both the press and the checked state,
// so the styles read `checked` for the look and the toggle's own hover and
// active states for the rest.
fn toggle_button_shell(
    theme: FluentTheme,
    checked: Prop<bool>,
    disabled: Prop<bool>,
    accessibility_label: Prop<Option<SharedString>>,
    change: impl Fn(bool) + 'static,
) -> nsh_base::ToggleElement {
    let palette = theme.palette;
    let hc = palette.high_contrast;
    let on = toggle_look(&palette, true);
    let off = toggle_look(&palette, false);
    let pending = signal(None::<Key>);
    let pressing = move || pending.get().is_some();
    let look = move |pick: fn(&ToggleLook) -> AdaptiveColor| toggle_field(checked, on, off, pick);
    let with_press = move |normal: fn(&ToggleLook) -> AdaptiveColor,
                           pressed: fn(&ToggleLook) -> AdaptiveColor| {
        toggle_field(checked, on, off, move |look| {
            if pressing() {
                pressed(look)
            } else {
                normal(look)
            }
        })
    };
    let resting = with_press(|look| look.resting, |look| look.pressed);
    let hover = with_press(|look| look.hover, |look| look.pressed);
    let pressed = move || look(|look| look.pressed);
    let edge = move || look(|look| look.pressed_edge);
    // WinUI transitions a single Background brush, not the stroke or text.
    // Absolute children are laid out inside the shell's reserved 1 DIP stroke.
    // A checked, enabled fill extends to the outer edge; its sizing changes
    // immediately while the same fill layer keeps animating its color.
    let outer_fill = move || checked.get();
    let fill = view()
        .absolute()
        .inset(move || px(if outer_fill() { -1.0 } else { 0.0 }))
        .rounded(move || {
            px(if outer_fill() {
                BUTTON_RADIUS
            } else {
                BUTTON_RADIUS - 1.0
            })
        })
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(resting)
        .group_hover_named(TOGGLE_GROUP, move |style| style.bg(hover))
        .group_active_named(TOGGLE_GROUP, move |style| style.bg(pressed()))
        .app_class(move || {
            let fill = if checked.get() { on.disabled_fill } else { off.disabled_fill };
            Some(format!(
                "{} group-disabled/{TOGGLE_GROUP}:inset-0! group-disabled/{TOGGLE_GROUP}:rounded-[3px]!",
                toggle_disabled_color("bg", fill),
            ).into())
        })
        .transition_colors()
        .duration(move || {
            if theme.reduced_motion() {
                0.0
            } else {
                FILL_TRANSITION_MS
            }
        })
        .ease_linear();
    // The stroke must paint over the fill, including translucent accents.
    let mut stroke = view()
        .absolute()
        .inset(px(-1.0))
        .rounded(px(BUTTON_RADIUS))
        .border_1()
        .border_color(with_press(|look| look.soft, |look| look.pressed_edge))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .group_hover_named(TOGGLE_GROUP, move |style| {
            style.border_color(with_press(|look| look.hover_edge, |look| look.pressed_edge))
        })
        .group_active_named(TOGGLE_GROUP, move |style| {
            style
                .border_color(edge())
                .border_t_color(edge())
                .border_b_color(edge())
        })
        .app_class(move || {
            let edge = if checked.get() {
                on.disabled_edge
            } else {
                off.disabled_edge
            };
            Some(toggle_disabled_color("border", edge).into())
        });
    if !hc {
        stroke = stroke
            .border_t_color(with_press(|look| look.top, |look| look.pressed_edge))
            .border_b_color(with_press(|look| look.bottom, |look| look.pressed_edge));
    }
    let change = Rc::new(change);
    let key_change = Rc::clone(&change);
    let button = nsh_base::toggle()
        .pressed(checked)
        .disabled(disabled)
        .accessibility_label(accessibility_label)
        .relative()
        .group_named(TOGGLE_GROUP)
        .min_h(px(32.0))
        .items_center()
        .justify_center()
        .rounded(px(BUTTON_RADIUS))
        .border_1()
        .border_color(CLEAR)
        .text_color(with_press(|look| look.ink, |look| look.ink_pressed))
        .hover(move |style| {
            style.text_color(with_press(|look| look.ink_hover, |look| look.ink_pressed))
        })
        .active(move |style| style.text_color(look(|look| look.ink_pressed)))
        .focus_visible(move |style| focus(style, palette))
        .disabled_style(move |style| style.text_color(look(|look| look.disabled_ink)))
        .child(fill)
        .child(stroke)
        .on_change(move |checked: &bool| change(*checked));
    toggle_keyboard(button, pending, disabled, move || {
        key_change(!checked.get_untracked())
    })
}

/// A button that keeps a checked state, like WinUI's `ToggleButton`: the
/// standard button while off, the accent button while on, and activating it
/// requests the opposite value. The callback proposes a value; the caller owns
/// `checked`, so the state can live in a signal and drive other content.
///
/// Space and Enter activate once on release. NSH owns pointer activation and
/// does not activate on release outside the button. Windows accessibility
/// exposes a button with `IToggleProvider` and an On or Off state.
///
/// WinUI's third, indeterminate state is not part of this control: the shell
/// carries a boolean only. Only the fill color animates (83 ms); its stroke,
/// foreground and `OuterBorderEdge` sizing update immediately.
pub fn fluent_toggle_button(
    label: impl Into<Prop<SharedString>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
) -> nsh_base::ToggleElement {
    let label = label.into();
    let checked = checked.into();
    let disabled = disabled.into();
    button_padding(toggle_button_shell(
        FluentTheme::current(),
        checked,
        disabled,
        Prop::bind(move || Some(label.get())),
        change,
    ))
    .child(button_text(label))
}

/// A toggle button with custom content and an optional accessible name
/// override. Supply a name when the content does not provide one. The shell
/// shares the states and fill of [`fluent_toggle_button`] but does not add
/// the text entry point's padding. The caller sizes and pads its content.
pub fn fluent_toggle_button_with(
    accessibility_label: Prop<Option<SharedString>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
    content: impl IntoElement,
) -> nsh_base::ToggleElement {
    toggle_button_shell(
        FluentTheme::current(),
        checked.into(),
        disabled.into(),
        accessibility_label,
        change,
    )
    .child(content)
}

/// An icon-only toggle button whose accessible name is supplied by the caller.
/// The icon is decorative and the caller sets the icon and button dimensions.
pub fn fluent_toggle_icon_button(
    accessibility_label: impl Into<Prop<SharedString>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
    icon: impl IntoElement,
) -> nsh_base::ToggleElement {
    let label = accessibility_label.into();
    fluent_toggle_button_with(
        Prop::bind(move || Some(label.get())),
        checked,
        disabled,
        change,
        view()
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
            .child(icon),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_off_look_is_the_standard_button() {
        let palette = Palette::STANDARD;
        let off = toggle_look(&palette, false);
        assert_eq!(off.resting, palette.control_fill);
        assert_eq!(off.hover, palette.control_fill_hover);
        assert_eq!(off.pressed, palette.control_fill_pressed);
        assert_eq!(off.disabled_fill, palette.control_fill_disabled);
        assert_eq!(off.ink, palette.ink);
        assert_eq!(off.ink_hover, palette.ink);
        assert_eq!(off.ink_pressed, palette.muted);
        assert_eq!(off.disabled_ink, palette.disabled_text);
        assert_eq!(off.soft, Palette::CONTROL_EDGE);
        assert_eq!(off.pressed_edge, Palette::CONTROL_EDGE);
        assert_eq!(off.disabled_edge, Palette::CONTROL_EDGE);
    }

    #[test]
    fn the_on_look_is_the_accent_button() {
        let palette = Palette::STANDARD;
        let on = toggle_look(&palette, true);
        assert_eq!(on.resting, palette.accent_fill);
        assert_eq!(on.hover, palette.accent_fill_hover);
        assert_eq!(on.pressed, palette.accent_fill_pressed);
        assert_eq!(on.disabled_fill, palette.accent_fill_disabled);
        assert_eq!(on.ink, palette.on_accent);
        assert_eq!(on.ink_hover, palette.on_accent);
        assert_eq!(on.ink_pressed, palette.on_accent_pressed);
        assert_eq!(on.disabled_ink, palette.on_accent_disabled);
        assert_eq!(on.soft, Palette::ACCENT_EDGE);
        assert_eq!(on.bottom, Palette::ACCENT_EDGE_STRONG);
        // WinUI drops the checked stroke while pressed and while disabled.
        assert_eq!(on.pressed_edge, CLEAR);
        assert_eq!(on.disabled_edge, CLEAR);
    }

    #[test]
    fn the_elevation_band_flips_only_in_the_light_theme() {
        // `ControlElevationBorderBrush` is flipped by the light dictionary and
        // left alone by the dark one, so the strong end is the bottom edge in
        // light and the top edge in dark.
        assert_eq!(TOGGLE_EDGE_TOP.light, Palette::CONTROL_EDGE.light);
        assert_eq!(TOGGLE_EDGE_TOP.dark, Palette::CONTROL_EDGE_STRONG.dark);
        assert_eq!(TOGGLE_EDGE_BOTTOM.light, Palette::CONTROL_EDGE_STRONG.light);
        assert_eq!(TOGGLE_EDGE_BOTTOM.dark, Palette::CONTROL_EDGE.dark);
    }

    #[test]
    fn high_contrast_uses_system_fills_and_drops_the_elevation() {
        let mut palette = FluentTheme::system().with_high_contrast_preview().palette();
        assert!(palette.high_contrast);
        // Make ButtonFace distinct from HighlightText; both are black in the
        // stock preview, so screenshots alone could miss a token mix-up.
        palette.control_fill = AdaptiveColor::rgb(0x201040, 0x201040);
        palette.accent_fill_pressed = palette.control_fill;
        assert_ne!(palette.accent_fill_pressed, palette.action_text);
        let off = toggle_look(&palette, false);
        let on = toggle_look(&palette, true);
        assert_eq!(off.soft, CLEAR);
        assert_eq!(off.top, CLEAR);
        assert_eq!(off.bottom, CLEAR);
        assert_eq!(off.ink, palette.accent_fill_hover);
        assert_eq!(off.ink_hover, palette.action);
        assert_eq!(on.soft, CLEAR);
        assert_eq!(on.hover, palette.accent_fill_hover);
        assert_eq!(on.hover_edge, on.hover);
        assert_eq!(on.ink_hover, palette.control_fill);
        assert_eq!(on.pressed, palette.action_text);
        assert_eq!(on.pressed_edge, on.pressed);
        assert_eq!(on.ink_pressed, palette.action);
    }
}
