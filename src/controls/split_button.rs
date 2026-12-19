//! WinUI's `SplitButton` and `ToggleSplitButton`: two independently invokable
//! halves that stay one tab stop, one control and one accessible name.
//!
//! The wrapper owns the keyboard, focus ring and accessibility node; the halves
//! are hidden from assistive technology. The secondary half opens the menu and
//! the primary half activates. A toggle split button also carries a checked
//! state, drawn as the accent button and announced as a pressed toggle button.

use std::rc::Rc;

use nsh_core::{
    AccessibilityActionDef, Checked, KeyCapture, KeyEvent, TouchEvent, TouchPhase,
    element::{ImageSrc, View},
    keymap::Key,
    prelude::*,
};

use super::button::{BUTTON_RADIUS, FILL_TRANSITION_MS, TOGGLE_EDGE_BOTTOM, TOGGLE_EDGE_TOP};
use super::drop_down_chevron::{CHEVRON_DOWN_ICON, ChevronMotion};
use super::interaction::{activation_key, button_activation_keys, focus};
use super::menu::anchored_menu;
use crate::theme::{FluentTheme, Palette, shade};

const PRIMARY_MIN_WIDTH: f32 = 35.0;
const SECONDARY_WIDTH: f32 = 35.0;
const CHEVRON_SIZE: f32 = 12.0;
const CHEVRON_TRAILING: f32 = 12.0;
const PRIMARY_FILL_GROUP: &str = "fluent-split-primary-fill";
const SECONDARY_FILL_GROUP: &str = "fluent-split-secondary-fill";

/// `ControlStrokeColorOnAccentTertiary`: the checked divider is black at 21.6%
/// in both themes.
const ON_ACCENT_DIVIDER: AdaptiveColor = AdaptiveColor {
    light: shade(55.0 / 255.0),
    dark: shade(55.0 / 255.0),
};

#[derive(Clone, Copy)]
struct HalfStyle {
    fill: AdaptiveColor,
    hover: AdaptiveColor,
    pressed: AdaptiveColor,
    edge: AdaptiveColor,
    top: AdaptiveColor,
    bottom: AdaptiveColor,
    /// Checked halves keep the accent gradient while a half is pressed;
    /// unchecked halves collapse to the flat stroke.
    keep_edge_on_press: bool,
    /// Checked halves drop their stroke while the flyout is open.
    clear_edge_when_open: bool,
}

/// The neutral `ControlElevationBorderBrush` band: the strong end is the top
/// edge in light and the bottom edge in dark. High contrast uses one flat edge.
fn neutral_edges(palette: Palette) -> (AdaptiveColor, AdaptiveColor, AdaptiveColor) {
    if palette.high_contrast {
        (palette.border, palette.border, palette.border)
    } else {
        (Palette::CONTROL_EDGE, TOGGLE_EDGE_TOP, TOGGLE_EDGE_BOTTOM)
    }
}

/// The standard button while off, the accent button while checked. Disabled is
/// shared: WinUI's disabled state wins over the checked state and keeps the
/// neutral stroke and disabled fill.
fn half_style(palette: Palette, checked: bool) -> HalfStyle {
    if checked {
        HalfStyle {
            fill: palette.accent_fill,
            hover: palette.accent_fill_hover,
            pressed: palette.accent_fill_pressed,
            // `AccentControlElevationBorderBrush` is strong at the bottom in
            // both themes, unlike the neutral band.
            edge: if palette.high_contrast {
                palette.border
            } else {
                Palette::ACCENT_EDGE
            },
            top: if palette.high_contrast {
                palette.border
            } else {
                Palette::ACCENT_EDGE
            },
            bottom: if palette.high_contrast {
                palette.border
            } else {
                Palette::ACCENT_EDGE_STRONG
            },
            keep_edge_on_press: true,
            clear_edge_when_open: true,
        }
    } else {
        let (edge, top, bottom) = neutral_edges(palette);
        HalfStyle {
            fill: palette.control_fill,
            hover: palette.control_fill_hover,
            pressed: palette.control_fill_pressed,
            edge,
            top,
            bottom,
            keep_edge_on_press: false,
            clear_edge_when_open: false,
        }
    }
}

fn forced_bg(color: AdaptiveColor) -> String {
    format!(
        "bg-[{}]! dark:bg-[{}]!",
        color.light.to_hex(),
        color.dark.to_hex()
    )
}

fn forced_text(color: AdaptiveColor) -> String {
    format!(
        "text-[{}]! dark:text-[{}]!",
        color.light.to_hex(),
        color.dark.to_hex()
    )
}

fn text_content(label: Prop<SharedString>) -> impl IntoElement {
    text(label)
        .text_size(px(14.0))
        .font_weight(FontWeight::NORMAL)
        .accessibility_elements_hidden(true)
}

/// A WinUI `SplitButton`: a primary half that activates and a secondary half
/// that opens a menu. See [`fluent_toggle_split_button`] for the variant with
/// a checked state.
pub fn fluent_split_button(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    press: impl Fn() + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let label = label.into();
    split_button(
        Prop::bind(move || Some(label.get())),
        false.into(),
        false,
        disabled.into(),
        open.into(),
        default_open,
        Rc::new(on_open_change),
        Rc::new(|_: bool| {}),
        Rc::new(press),
        text_content(label),
        items,
    )
}

/// A WinUI `ToggleSplitButton`: the primary half toggles the caller-owned
/// `checked` value and also reports its click, while the secondary half opens
/// the menu. The callback proposes the next value; the caller owns `checked`,
/// so the state can live in a signal and drive other content.
///
/// Checked draws the accent button, keeps the accent border while a half is
/// pressed, drops the stroke while the flyout is open, and exposes a pressed
/// toggle-button state to assistive technology. The accessibility Toggle
/// action proposes a checked value without calling `press`.
#[allow(clippy::too_many_arguments)]
pub fn fluent_toggle_split_button(
    label: impl Into<Prop<SharedString>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    on_checked_change: impl Fn(bool) + 'static,
    press: impl Fn() + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let label = label.into();
    split_button(
        Prop::bind(move || Some(label.get())),
        checked.into(),
        true,
        disabled.into(),
        open.into(),
        default_open,
        Rc::new(on_open_change),
        Rc::new(on_checked_change),
        Rc::new(press),
        text_content(label),
        items,
    )
}

/// A toggle split button with custom content, such as an icon, and an optional
/// accessible name override. Supply a name when the content does not provide
/// one. The caller sizes and pads the content.
#[allow(clippy::too_many_arguments)]
pub fn fluent_toggle_split_button_with(
    accessibility_label: Prop<Option<SharedString>>,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    on_checked_change: impl Fn(bool) + 'static,
    press: impl Fn() + 'static,
    content: impl IntoElement,
    items: impl IntoElement,
) -> impl IntoElement {
    split_button(
        accessibility_label,
        checked.into(),
        true,
        disabled.into(),
        open.into(),
        default_open,
        Rc::new(on_open_change),
        Rc::new(on_checked_change),
        Rc::new(press),
        content,
        items,
    )
}

#[allow(clippy::too_many_arguments)]
fn split_button(
    name: Prop<Option<SharedString>>,
    checked: Prop<bool>,
    toggles: bool,
    disabled: Prop<bool>,
    open: Prop<Option<bool>>,
    default_open: bool,
    on_open_change: Rc<dyn Fn(bool)>,
    on_checked_change: Rc<dyn Fn(bool)>,
    press: Rc<dyn Fn()>,
    content: impl IntoElement,
    items: impl IntoElement,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let palette = theme.palette;
    let local_open = signal(default_open);
    let is_open = computed(move || open.get().unwrap_or_else(|| local_open.get()));
    let request_open = stored(Rc::clone(&on_open_change));
    let change = move |next: bool| {
        if next == is_open.get_untracked() || (next && disabled.get_untracked()) {
            return;
        }
        request_open.get()(next);
        if open.get_untracked().is_none() {
            local_open.set(next);
        }
    };

    let primary_down = signal(false);
    let secondary_down = signal(false);
    let pending_key = signal(None::<Key>);
    effect(move || {
        if disabled.get() {
            primary_down.set(false);
            secondary_down.set(false);
            pending_key.set(None);
        }
    });

    let both_pressed = move || is_open.get() || pending_key.get().is_some();
    let is_checked = move || toggles && checked.get();

    let toggle = move || {
        if !disabled.get_untracked() {
            on_checked_change(!checked.get_untracked());
        }
    };
    let activate = {
        let press = Rc::clone(&press);
        let toggle = toggle.clone();
        move || {
            // A pointer release can arrive after the control became disabled.
            if disabled.get_untracked() {
                return;
            }
            if toggles {
                toggle();
            }
            press();
        }
    };

    let (checked_hover_ink, checked_pressed_ink, chevron_rest_ink, chevron_hot_ink) =
        if palette.high_contrast {
            (
                palette.control_fill,      // ButtonFace on ButtonText when hovered
                palette.accent_fill_hover, // ButtonText on ButtonFace when pressed
                palette.accent_fill_hover,
                palette.action,
            )
        } else {
            (
                palette.on_accent,
                palette.on_accent_pressed,
                palette.muted,
                palette.ink_tertiary,
            )
        };
    let primary_ink = move || {
        if is_checked() {
            palette.on_accent
        } else {
            palette.ink
        }
    };
    let primary_hot = move || {
        if is_checked() {
            checked_hover_ink
        } else {
            palette.ink
        }
    };
    let primary_pressed = move || {
        if is_checked() {
            checked_pressed_ink
        } else {
            palette.ink
        }
    };
    let chevron_ink = move || {
        if is_checked() {
            palette.on_accent
        } else {
            chevron_rest_ink
        }
    };
    let chevron_hot = move || {
        if is_checked() {
            checked_hover_ink
        } else {
            chevron_hot_ink
        }
    };
    let chevron_pressed = move || {
        if is_checked() {
            checked_pressed_ink
        } else {
            chevron_hot_ink
        }
    };

    let primary = split_half(
        theme,
        PRIMARY_FILL_GROUP,
        disabled,
        primary_down,
        both_pressed,
        is_checked,
        move || is_open.get(),
    )
    .on_press_down(move || primary_down.set(true))
    .on_press_up(move || primary_down.set(false))
    .on_press(activate.clone())
    .child(
        view()
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
            .text_color(primary_ink)
            .group_hover_named(PRIMARY_FILL_GROUP, move |style| {
                style.text_color(primary_hot)
            })
            .group_active_named(PRIMARY_FILL_GROUP, move |style| {
                style.text_color(primary_pressed)
            })
            .app_class(move || {
                if disabled.get() {
                    Some(forced_text(palette.disabled_text).into())
                } else if primary_down.get() || both_pressed() {
                    Some(forced_text(primary_pressed()).into())
                } else {
                    None
                }
            })
            .child(content),
    );

    let chevron = view()
        .size(px(CHEVRON_SIZE))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .text_color(chevron_ink)
        .group_hover_named(SECONDARY_FILL_GROUP, move |style| {
            style.text_color(chevron_hot)
        })
        .group_active_named(SECONDARY_FILL_GROUP, move |style| {
            style.text_color(chevron_pressed)
        })
        .app_class(move || {
            if disabled.get() {
                Some(forced_text(palette.disabled_text).into())
            } else if secondary_down.get() || both_pressed() {
                Some(forced_text(chevron_pressed()).into())
            } else {
                None
            }
        })
        .child(svg(ImageSrc::svg_markup(CHEVRON_DOWN_ICON)).size_full());

    let motion = ChevronMotion::new(theme, disabled, secondary_down);
    let secondary = split_half(
        theme,
        SECONDARY_FILL_GROUP,
        disabled,
        secondary_down,
        both_pressed,
        is_checked,
        move || is_open.get(),
    )
    .items_end()
    .pr(px(CHEVRON_TRAILING))
    .on_press_down(move || secondary_down.set(true))
    .on_press_up(move || secondary_down.set(false))
    .on_press(move || {
        change(true);
        motion.tap();
    })
    .child(view().bind_translate_y(&motion.offset).child(chevron));

    let control_ref = element_ref();
    let wrapper = view()
        .relative()
        .flex_row()
        .h(px(32.0))
        .rounded(px(BUTTON_RADIUS))
        .overflow_hidden()
        .role(AccessibilityRole::Button)
        .optional_label(name)
        .accessibility_state(move || AccessibilityState {
            expanded: Some(is_open.get()),
            has_popup: true,
            pressed: if toggles {
                Some(if is_checked() {
                    Checked::True
                } else {
                    Checked::False
                })
            } else {
                None
            },
            ..Default::default()
        })
        .disabled(disabled)
        .focusable(move || !disabled.get())
        .focus_visible(move |style| focus(style, palette))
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
        .on_accessibility_action(move |action: &str| match action {
            // NSH sends TogglePattern through "activate" for a pressed button.
            // WinUI's peer toggles without invoking the primary click callback.
            "activate" if toggles => toggle(),
            "activate" if !disabled.get_untracked() => press(),
            "expand" => change(true),
            "collapse" => change(false),
            _ => {}
        })
        .capture_keys(KeyCapture::keys(button_activation_keys()))
        .on_key_down(move |event: &KeyEvent| {
            if event.repeat || disabled.get_untracked() {
                return;
            }
            if event.default_prevented {
                if pending_key.get_untracked().is_none()
                    && let Some(key) = activation_key(event)
                {
                    pending_key.set(Some(key));
                }
                return;
            }
            let modifiers = event.modifiers;
            if modifiers.ctrl || modifiers.cmd || modifiers.alt_graph || modifiers.shift {
                return;
            }
            match event.key.as_str() {
                "F4" if !modifiers.alt => change(true),
                "ArrowDown" if modifiers.alt => change(true),
                _ => {}
            }
        })
        .on_key_up(move |event: &KeyEvent| {
            if let Some(key) = activation_key(event)
                && pending_key.get_untracked() == Some(key)
            {
                pending_key.set(None);
                activate();
            }
        })
        .on_blur(move || pending_key.set(None))
        .on_touch(move |event: &TouchEvent| {
            if event.phase == TouchPhase::Cancel {
                primary_down.set(false);
                secondary_down.set(false);
            }
        })
        .child(primary)
        .child(secondary)
        .element_ref(&control_ref);

    anchored_menu(
        theme,
        move || is_open.get(),
        change,
        control_ref,
        wrapper,
        items,
    )
}

fn split_half(
    theme: FluentTheme,
    group: &'static str,
    disabled: Prop<bool>,
    down: Signal<bool>,
    both_pressed: impl Fn() -> bool + Copy + 'static,
    checked: impl Fn() -> bool + Copy + 'static,
    is_open: impl Fn() -> bool + Copy + 'static,
) -> View {
    let palette = theme.palette;
    let left = group == PRIMARY_FILL_GROUP;
    let rest_style = half_style(palette, false);
    let checked_style = half_style(palette, true);
    // WinUI's disabled state wins over checked: a disabled toggle split
    // button keeps the neutral disabled fill, stroke and foreground.
    let look = move || {
        if checked() && !disabled.get() {
            checked_style
        } else {
            rest_style
        }
    };
    let flat_edge = move || -> Option<AdaptiveColor> {
        let style = look();
        if disabled.get() {
            return Some(style.edge);
        }
        if style.clear_edge_when_open && is_open() {
            return Some(AdaptiveColor::TRANSPARENT);
        }
        if !style.keep_edge_on_press && (down.get() || both_pressed()) {
            return Some(style.edge);
        }
        None
    };

    let fill = view()
        .absolute()
        .inset(px(0.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(move || look().fill)
        // Keep both fills dynamic: a style value captured here would freeze
        // the checked look at build time and keep the accent hover after the
        // button is toggled back off.
        .group_hover_named(group, move |style| style.bg(move || look().hover))
        .group_active_named(group, move |style| style.bg(move || look().pressed))
        .app_class(move || {
            let style = look();
            if disabled.get() {
                // WinUI's disabled state wins over checked and uses the
                // neutral disabled fill, not the checked accent.
                Some(forced_bg(palette.control_fill_disabled).into())
            } else if down.get() || both_pressed() {
                Some(forced_bg(style.pressed).into())
            } else {
                None
            }
        })
        .transition_colors()
        .duration(if theme.reduced_motion() {
            0.0
        } else {
            FILL_TRANSITION_MS
        })
        .ease_linear();
    let fill = if left {
        // WinUI paints `PrimaryBackgroundGrid` across the primary and the
        // separator, so the `ControlStrokeColorOnAccentTertiary` divider
        // composites over the accent fill. Keeping the divider inside the
        // fill also keeps it inside the 1 DIP top and bottom stroke, so it
        // can never poke above the button edge.
        let divider = view()
            .absolute()
            .top(px(0.0))
            .right(px(0.0))
            .bottom(px(0.0))
            .w(px(1.5))
            .bg(move || {
                if palette.high_contrast {
                    palette.border
                } else if checked() && !disabled.get() {
                    ON_ACCENT_DIVIDER
                } else {
                    Palette::CONTROL_EDGE
                }
            })
            // Fade with the fill: switching the token instantly while the
            // accent fill is still fading out flashes a near-white line.
            .transition_colors()
            .duration(if theme.reduced_motion() {
                0.0
            } else {
                FILL_TRANSITION_MS
            })
            .ease_linear()
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true);
        fill.rounded_tl(px(BUTTON_RADIUS))
            .rounded_bl(px(BUTTON_RADIUS))
            .child(divider)
    } else {
        fill.rounded_tr(px(BUTTON_RADIUS))
            .rounded_br(px(BUTTON_RADIUS))
    };

    let mut half = view()
        .disabled(disabled)
        .focusable(false)
        .accessibility_elements_hidden(true)
        .relative()
        .group_named(group)
        .items_center()
        .justify_center()
        .h_full()
        .min_w(px(PRIMARY_MIN_WIDTH))
        .border_t(px(1.0))
        .border_b(px(1.0))
        .border_t_color(move || flat_edge().unwrap_or_else(|| look().top))
        .border_b_color(move || flat_edge().unwrap_or_else(|| look().bottom))
        .child(fill);
    if left {
        half = half
            .px(px(11.0))
            // The divider is painted inside the primary fill, so its 1.5 DIP
            // replaces the layout width of the old sibling divider.
            .pr(px(12.5))
            .border_l(px(1.0))
            .border_l_color(move || flat_edge().unwrap_or_else(|| look().edge))
            .rounded_tl(px(BUTTON_RADIUS))
            .rounded_bl(px(BUTTON_RADIUS));
    } else {
        half = half
            .min_w(px(SECONDARY_WIDTH))
            .border_r(px(1.0))
            .border_r_color(move || flat_edge().unwrap_or_else(|| look().edge))
            .rounded_tr(px(BUTTON_RADIUS))
            .rounded_br(px(BUTTON_RADIUS));
    }
    half
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unchecked_half_is_the_standard_split_button() {
        let palette = Palette::STANDARD;
        let half = half_style(palette, false);
        assert_eq!(half.fill, palette.control_fill);
        assert_eq!(half.hover, palette.control_fill_hover);
        assert_eq!(half.pressed, palette.control_fill_pressed);
        assert_eq!(half.edge, Palette::CONTROL_EDGE);
        assert_eq!(half.top, TOGGLE_EDGE_TOP);
        assert_eq!(half.bottom, TOGGLE_EDGE_BOTTOM);
        assert!(!half.keep_edge_on_press);
        assert!(!half.clear_edge_when_open);
    }

    #[test]
    fn the_checked_half_is_the_accent_split_button() {
        let palette = Palette::STANDARD;
        let half = half_style(palette, true);
        assert_eq!(half.fill, palette.accent_fill);
        assert_eq!(half.hover, palette.accent_fill_hover);
        assert_eq!(half.pressed, palette.accent_fill_pressed);
        assert_eq!(half.edge, Palette::ACCENT_EDGE);
        assert_eq!(half.top, Palette::ACCENT_EDGE);
        // `AccentControlElevationBorderBrush` is strong at the bottom in both
        // themes, unlike the neutral band.
        assert_eq!(half.bottom, Palette::ACCENT_EDGE_STRONG);
        // Checked halves keep the accent stroke while pressed but drop it
        // while the flyout is open.
        assert!(half.keep_edge_on_press);
        assert!(half.clear_edge_when_open);
    }

    #[test]
    fn high_contrast_checked_halves_use_the_system_border() {
        let mut palette = FluentTheme::system().with_high_contrast_preview().palette();
        palette.high_contrast = true;
        let half = half_style(palette, true);
        assert_eq!(half.fill, palette.accent_fill);
        assert_eq!(half.edge, palette.border);
        assert_eq!(half.top, palette.border);
        assert_eq!(half.bottom, palette.border);
    }

    #[test]
    fn the_checked_divider_is_black_at_21_6_percent_in_both_themes() {
        assert_eq!(ON_ACCENT_DIVIDER.light, shade(55.0 / 255.0));
        assert_eq!(ON_ACCENT_DIVIDER.dark, shade(55.0 / 255.0));
    }
}
