//! Fluent styling over the published NSH base controls.

use std::rc::Rc;

use nsh_base::{ContextMenuEvents, context_menu, menu_item};
use nsh_core::{
    KeyCapture, KeyEvent,
    element::{
        ElementRef, ImageSrc, KeyOptions, StyleRefinement, after_render, on_key_with, overlay, svg,
    },
    keymap::{Key, Keystroke, Modifiers, When},
    prelude::*,
};

mod auto_suggest_box;
mod checkbox;
mod combo_box;
mod drop_down_chevron;
mod radio;
mod radio_group_layout;
mod repeat_button;
mod slider;
mod split_button;
mod toggle_switch;

pub use self::auto_suggest_box::{
    AutoSuggestBoxOptions, AutoSuggestItem, AutoSuggestSubmission, fluent_auto_suggest_box,
};
use self::checkbox::CheckboxMotion;
pub use self::checkbox::CheckboxState;
pub use self::combo_box::fluent_combo_box;
use self::drop_down_chevron::ChevronMotion;
pub use self::slider::{
    SliderOrientation, SliderSettings, SliderSnapTo, SliderTickPlacement, fluent_slider,
    fluent_slider_with_commit,
};
pub use self::split_button::{
    fluent_split_button, fluent_toggle_split_button, fluent_toggle_split_button_with,
};
pub use self::toggle_switch::{fluent_toggle_switch, fluent_toggle_switch_with_content};
use crate::{
    material::{ACRYLIC_FALLBACK, acrylic_style, acrylic_texture, transparency_enabled},
    theme::{FluentTheme, Palette},
};

/// Visual treatment of a button, named the way WinUI names its button styles.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ButtonAppearance {
    /// `DefaultButtonStyle`: the standard button.
    #[default]
    Default,
    /// `AccentButtonStyle`: the emphasized button, on the accent fill.
    Accent,
    /// `SubtleButtonStyle`: no fill until the pointer is on it.
    Subtle,
}

const CLEAR: AdaptiveColor = AdaptiveColor::TRANSPARENT;

const FILL_TRANSITION_MS: f32 = 83.0;
const BUTTON_RADIUS: f32 = 4.0;
const BUTTON_FILL_GROUP: &str = "fluent-button-fill";
const TOGGLE_GROUP: &str = "fluent-toggle-button";
const LINK_GROUP: &str = "fluent-link-fill";

fn focus(style: StyleRefinement, palette: Palette) -> StyleRefinement {
    style
        .outline(px(2.0))
        .outline_offset(px(2.0))
        .outline_color(if palette.high_contrast {
            palette.focus
        } else {
            palette.ink
        })
}

/// A text button with a constant or reactive label shared by its text and accessible name.
/// Native NSH owns pointer and keyboard activation.
pub fn fluent_button(
    label: impl Into<Prop<SharedString>>,
    appearance: ButtonAppearance,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let label = label.into();
    button_padding(button_shell(
        FluentTheme::current(),
        appearance,
        disabled.into(),
        Prop::bind(move || Some(label.get())),
    ))
    .on_press(press)
    .child(button_text(label))
}

/// WinUI's default `RepeatButton.Delay`: time between the initial activation and the first repeat.
pub const REPEAT_DELAY_MS: u64 = 250;

/// WinUI's default `RepeatButton.Interval`: the gap between repeated activations.
pub const REPEAT_INTERVAL_MS: u64 = 250;

/// A button that activates on pointer down or on Space/Enter key down and
/// repeats while that input is held. Releasing, leaving the button with the
/// pointer, losing keyboard focus during a key hold, or disabling stops it.
/// An assistive-technology activation calls `press` once without repeating.
pub fn fluent_repeat_button(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    fluent_repeat_button_with(label, disabled, REPEAT_DELAY_MS, REPEAT_INTERVAL_MS, press)
}

/// A repeat button with a custom delay and interval in milliseconds.
/// A zero delay skips the initial wait and starts the interval after the
/// immediate activation. The interval is at least one millisecond.
pub fn fluent_repeat_button_with(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    delay_ms: u64,
    interval_ms: u64,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    repeat_button::repeat_button(
        label.into(),
        disabled.into(),
        delay_ms,
        interval_ms,
        Rc::new(press),
    )
}

/// A button with custom content and an optional accessible name override.
/// Supply a name when the content does not provide one. Native NSH owns
/// activation, and the shell shares its appearance and states with [`fluent_button`].
///
/// The content owns its size and its padding: the shell leaves both to the
/// caller (a graphic button sets `size`, a long-text button `max_w` or
/// `w_full` and `px_*`), so the same call serves a 50 DIP icon tile and a
/// stretched sentence. It keeps a 32 DIP minimum height, the default Fluent
/// button height.
///
/// The accessible name can be a constant or a reactive value.
pub fn fluent_button_with(
    accessibility_label: Prop<Option<SharedString>>,
    appearance: ButtonAppearance,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
    content: impl IntoElement,
) -> nsh_base::ButtonElement {
    button_shell(
        FluentTheme::current(),
        appearance,
        disabled.into(),
        accessibility_label,
    )
    .on_press(press)
    .child(content)
}

/// An icon-only button whose accessible name is supplied by the caller.
/// The icon is decorative and the caller sets the icon and button dimensions.
pub fn fluent_icon_button(
    accessibility_label: impl Into<Prop<SharedString>>,
    appearance: ButtonAppearance,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
    icon: impl IntoElement,
) -> nsh_base::ButtonElement {
    let label = accessibility_label.into();
    fluent_button_with(
        Prop::bind(move || Some(label.get())),
        appearance,
        disabled,
        press,
        view()
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
            .child(icon),
    )
}

// WinUI's 11/5/11/6 content padding for text buttons.
fn button_padding<T: Styled>(button: T) -> T {
    button.px(px(11.0)).pt(px(5.0)).pb(px(6.0))
}

fn button_text(label: Prop<SharedString>) -> nsh_core::element::Text {
    text(label)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(14.0))
        .accessibility_elements_hidden(true)
}

// Regular and drop-down buttons share the native Button shell.
fn button_shell(
    theme: FluentTheme,
    appearance: ButtonAppearance,
    disabled: Prop<bool>,
    accessibility_label: Prop<Option<SharedString>>,
) -> nsh_base::ButtonElement {
    button_chrome(
        nsh_base::button()
            .disabled(disabled)
            .accessibility_label(accessibility_label),
        theme,
        appearance,
        disabled,
        None,
    )
}

// A repeat button supplies its own held state; ordinary buttons keep their
// native active selectors and native press behavior.
trait ButtonSurface: Styled + ParentElement {
    fn button_variants(
        self,
        hover: impl FnOnce(StyleRefinement) -> StyleRefinement,
        active: impl FnOnce(StyleRefinement) -> StyleRefinement,
        focus_visible: impl FnOnce(StyleRefinement) -> StyleRefinement,
        disabled: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self;
}

impl ButtonSurface for nsh_base::ButtonElement {
    fn button_variants(
        self,
        hover: impl FnOnce(StyleRefinement) -> StyleRefinement,
        active: impl FnOnce(StyleRefinement) -> StyleRefinement,
        focus_visible: impl FnOnce(StyleRefinement) -> StyleRefinement,
        disabled: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.hover(hover)
            .active(active)
            .focus_visible(focus_visible)
            .disabled_style(disabled)
    }
}

impl ButtonSurface for nsh_core::element::View {
    fn button_variants(
        self,
        hover: impl FnOnce(StyleRefinement) -> StyleRefinement,
        _active: impl FnOnce(StyleRefinement) -> StyleRefinement,
        focus_visible: impl FnOnce(StyleRefinement) -> StyleRefinement,
        disabled: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.hover(hover)
            .focus_visible(focus_visible)
            .disabled_style(disabled)
    }
}

fn button_chrome<T: ButtonSurface>(
    shell: T,
    theme: FluentTheme,
    appearance: ButtonAppearance,
    disabled: Prop<bool>,
    held: Option<Prop<bool>>,
) -> T {
    use ButtonAppearance::*;
    let palette = theme.palette;
    let accent = appearance == Accent;
    let subtle = appearance == Subtle;
    // WinUI's fills are translucent layers, not solid colours: the button keeps
    // one fill and swaps to `ControlFillColorSecondary` / `…Tertiary` under the
    // pointer and while pressed, so whatever sits behind it shows through.
    let resting = if accent {
        palette.accent_fill
    } else if subtle && !palette.high_contrast {
        CLEAR
    } else {
        palette.control_fill
    };
    // WinUI paints the border as a vertical gradient over a three-pixel band:
    // `ControlStrokeColorSecondary` (16% black in the light theme) inside the
    // band, `ControlStrokeColorDefault` (6%) everywhere else. The light theme
    // dictionary flips that brush with `ScaleTransform ScaleY="-1"`, so in the
    // light theme the band lands on the bottom edge; the dark dictionary leaves
    // it alone, so there it stays on top. The accent brush carries the flip in
    // both dictionaries, so an accent button always has its 40% edge below.
    // NSH borders take one colour per side, so the strong end gets its own side
    // and the other three take the soft end; the three-pixel fade is not drawn.
    let soft = if palette.high_contrast {
        if accent { palette.action } else { CLEAR }
    } else {
        match appearance {
            Accent => Palette::ACCENT_EDGE,
            Default => Palette::CONTROL_EDGE,
            Subtle => CLEAR,
        }
    };
    let elevated = !palette.high_contrast && !subtle;
    // Light first: the standard button has the soft end up and the strong end
    // down, the accent one keeps its strong end down either way.
    let (top_edge, bottom_edge) = if accent {
        (Palette::ACCENT_EDGE, Palette::ACCENT_EDGE_STRONG)
    } else if elevated {
        (Palette::CONTROL_EDGE, Palette::CONTROL_EDGE_STRONG)
    } else {
        (soft, soft)
    };
    let flipped = elevated && !accent;
    // `ControlFillColorSecondary` / `…Tertiary`, `SubtleFillColorSecondary` /
    // `…Tertiary`, or the accent at 90% / 80% — one layer each, over the page.
    let hover = match appearance {
        Accent => palette.accent_fill_hover,
        Subtle => palette.subtle_fill_hover,
        Default => palette.control_fill_hover,
    };
    let pressed = match appearance {
        Accent => palette.accent_fill_pressed,
        Subtle => palette.subtle_fill_pressed,
        Default => palette.control_fill_pressed,
    };
    let ink = if accent {
        palette.on_accent
    } else if palette.high_contrast {
        // Accent's high-contrast hover fill also uses the system ButtonText color.
        palette.accent_fill_hover
    } else {
        palette.ink
    };
    let ink_hover = if palette.high_contrast {
        if accent {
            palette.control_fill
        } else {
            palette.action
        }
    } else {
        ink
    };
    let ink_pressed = if accent {
        palette.on_accent_pressed
    } else if palette.high_contrast {
        palette.action
    } else {
        palette.muted
    };
    let disabled_fill = if accent {
        palette.accent_fill_disabled
    } else if subtle && !palette.high_contrast {
        CLEAR
    } else {
        palette.control_fill_disabled
    };
    let disabled_ink = if accent {
        palette.on_accent_disabled
    } else {
        palette.disabled_text
    };

    // WinUI fills from the inner border edge and animates only its background.
    // The absolute child follows the native button state and takes no input.
    let disabled_background = format!(
        "group-disabled/{BUTTON_FILL_GROUP}:bg-[{}]! dark:group-disabled/{BUTTON_FILL_GROUP}:bg-[{}]!",
        disabled_fill.light.to_hex(),
        disabled_fill.dark.to_hex(),
    );
    let is_held = move || held.is_some_and(|held| held.get());
    let mut fill = view()
        .absolute()
        .inset_0()
        .rounded(px(BUTTON_RADIUS - 1.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(resting)
        .group_hover_named(BUTTON_FILL_GROUP, move |style| style.bg(hover))
        .app_class(Some(disabled_background.into()))
        .transition_colors()
        .duration(move || {
            if theme.reduced_motion() {
                0.0
            } else {
                FILL_TRANSITION_MS
            }
        })
        .ease_linear();
    if held.is_some() {
        fill = fill
            .bg(move || if is_held() { pressed } else { resting })
            .group_hover_named(BUTTON_FILL_GROUP, move |style| {
                style.bg(move || if is_held() { pressed } else { hover })
            });
    } else {
        fill = fill.group_active_named(BUTTON_FILL_GROUP, move |style| style.bg(pressed));
    }
    let pressed_style = move |style: StyleRefinement| {
        let style = style.text_color(ink_pressed);
        if accent {
            style.border_color(CLEAR)
        } else if palette.high_contrast {
            style.border_color(palette.action_text)
        } else if subtle {
            style.border_color(pressed)
        } else {
            // Pressing collapses the gradient: every side takes the soft end.
            style.border_t_color(soft).border_b_color(soft)
        }
    };
    let hover_style = move |style: StyleRefinement| {
        if held.is_some() {
            let style = style.text_color(move || if is_held() { ink_pressed } else { ink_hover });
            if palette.high_contrast {
                return style.border_color(move || {
                    if is_held() {
                        palette.action_text
                    } else {
                        palette.action
                    }
                });
            }
            return style;
        }
        let style = style.text_color(ink_hover);
        if palette.high_contrast {
            style.border_color(palette.action)
        } else if subtle {
            style.border_color(hover)
        } else {
            style
        }
    };
    let mut shell = shell
        .relative()
        .group_named(BUTTON_FILL_GROUP)
        .min_h(px(32.0))
        .items_center()
        .justify_center()
        .rounded(px(BUTTON_RADIUS))
        .border_1()
        .border_color(soft)
        .text_color(ink)
        .button_variants(
            hover_style,
            pressed_style,
            move |style| focus(style, palette),
            move |style| {
                style.text_color(disabled_ink).border_color(
                    if accent || subtle || palette.high_contrast {
                        CLEAR
                    } else {
                        Palette::CONTROL_EDGE
                    },
                )
            },
        )
        .child(fill);
    if elevated {
        let disabled_edges = disabled;
        shell = shell
            .border_t_color(move || {
                if disabled.get() || is_held() {
                    soft
                } else {
                    top_edge
                }
            })
            .border_b_color(move || {
                if disabled.get() || is_held() {
                    soft
                } else {
                    bottom_edge
                }
            });
        if flipped {
            // The dark dictionary leaves the gradient unflipped, so the band
            // climbs back to the top there.
            shell = shell.dark(move |style| {
                style
                    .border_t_color(move || {
                        if disabled_edges.get() || is_held() {
                            soft
                        } else {
                            bottom_edge
                        }
                    })
                    .border_b_color(move || {
                        if disabled_edges.get() || is_held() {
                            soft
                        } else {
                            top_edge
                        }
                    })
            });
        }
    }
    if held.is_some() {
        shell.style_when(is_held, pressed_style)
    } else {
        shell
    }
}

// WinUI's elevation brushes are one vertical gradient whose light dictionary
// flips with `ScaleTransform ScaleY="-1"` and whose dark dictionary does not,
// so the strong edge sits on the bottom in light and on the top in dark. The pair
// is folded into one constant per side: a `dark` override could not also let a
// pressed toggle collapse both sides to the soft colour.
const TOGGLE_EDGE_TOP: AdaptiveColor = AdaptiveColor {
    light: Palette::CONTROL_EDGE.light,
    dark: Palette::CONTROL_EDGE_STRONG.dark,
};
const TOGGLE_EDGE_BOTTOM: AdaptiveColor = AdaptiveColor {
    light: Palette::CONTROL_EDGE_STRONG.light,
    dark: Palette::CONTROL_EDGE.dark,
};

/// The two looks a toggle button switches between. WinUI's toggle button is the
/// standard button while it is off and the accent button while it is on, so the
/// fields restate [`button_shell`]'s `Default` and `Accent` colours as data.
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

// Component roots accept native listeners (but not a key-capture host prop).
// Attach the focus and release listeners without changing the public builder.
struct ToggleInput(nsh_base::ToggleElement);

impl IntoElement for ToggleInput {
    fn into_element(self) -> AnyElement {
        self.0.into_element()
    }
}

impl Element for ToggleInput {
    fn node(&mut self) -> &mut nsh_core::element::ElNode {
        self.0.node()
    }
}

impl Interactive for ToggleInput {}

fn toggle_keyboard(
    button: nsh_base::ToggleElement,
    pending: Signal<Option<Key>>,
    disabled: Prop<bool>,
    activate: impl Fn() + 'static,
) -> nsh_base::ToggleElement {
    let focused = signal(false);
    effect(move || {
        if !focused.get() || disabled.get() {
            pending.set(None);
            return;
        }
        // The focus-scoped shortcuts consume native key-down activation and
        // its repeats; pointer presses and UIA continue to use NSH's Toggle.
        for (key, stroke) in [(Key::Enter, "enter"), (Key::Char(' '), "space")] {
            for stroke in [stroke.to_owned(), format!("shift+{stroke}")] {
                on_key_with(
                    &stroke,
                    KeyOptions {
                        for_focus: true,
                        ..Default::default()
                    },
                    move |_| {
                        if focused.get_untracked()
                            && !disabled.get_untracked()
                            && pending.get_untracked().is_none()
                        {
                            pending.set(Some(key));
                        }
                    },
                );
            }
        }
    });
    ToggleInput(button)
        .on_focus(move || focused.set(true))
        .on_blur(move || {
            focused.set(false);
            pending.set(None);
        })
        .on_key_up(move |event: &KeyEvent| {
            if let Some(key) = activation_key(event)
                && pending.get_untracked() == Some(key)
            {
                pending.set(None);
                if focused.get_untracked() && !disabled.get_untracked() {
                    activate();
                }
            }
        })
        .0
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

// WinUI's 11/5/11/6 content padding for text buttons.
fn toggle_padding(button: nsh_base::ToggleElement) -> nsh_base::ToggleElement {
    button.px(px(11.0)).pt(px(5.0)).pb(px(6.0))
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
    toggle_padding(toggle_button_shell(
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

/// A three-state checkbox. The callback proposes a value; the caller owns it.
pub fn fluent_checkbox(
    label: &'static str,
    state: impl Into<Prop<CheckboxState>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(CheckboxState) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let palette = theme.palette;
    let state = state.into();
    let disabled = disabled.into();
    let motion = CheckboxMotion::new(theme, state);
    nsh_base::checkbox()
        .accessibility_label(label)
        .checked(move || state.get() == CheckboxState::Checked)
        .indeterminate(move || state.get() == CheckboxState::Mixed)
        .disabled(disabled)
        .on_change(move |checked: &bool| {
            change(if *checked {
                CheckboxState::Checked
            } else {
                CheckboxState::Unchecked
            })
        })
        // `CheckBoxHeight`, `CheckBoxMinWidth` and `CheckBoxPadding`: the mark
        // sits at the control's left edge and the label starts at 28 DIP with
        // its first line 5 DIP down.
        .min_h(px(32.0))
        .min_w(px(120.0))
        .max_w(relative(1.0))
        .self_start()
        .flex_row()
        .items_start()
        .gap_2()
        .px(px(0.0))
        .bg(if palette.high_contrast {
            palette.surface
        } else {
            AdaptiveColor::TRANSPARENT
        })
        .rounded(px(4.0))
        .group_named(checkbox::GROUP)
        .focus_visible(move |s| focus(s, palette))
        .indicator_style(|s| {
            s.size(px(checkbox::MARK_SIZE))
                .flex_shrink_0()
                .relative()
                .self_center()
        })
        .indicator(checkbox::indicator(palette, motion, state, disabled))
        .child(
            view().pt(px(5.0)).min_w(px(0.0)).flex_shrink(1.0).child(
                text(label)
                    .text_size(px(14.0))
                    .text_color(move || checkbox::label_ink(palette, state.get(), disabled.get()))
                    .accessibility_elements_hidden(true),
            ),
        )
}

/// Groups radios without taking ownership of their selected value.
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
    let list = radio_group_layout::options(header, row, options);
    let mut group = view().flex_col().items_start();
    if !header.is_empty() {
        group = group.child(
            view()
                .mb(px(radio::HEADER_GAP))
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
            .child(radio::indicator(theme.palette, theme, checked, disabled))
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
        .min_h(px(radio::MIN_HEIGHT))
        .min_w(px(radio::MIN_WIDTH))
        .max_w(relative(1.0))
        .self_start()
        .flex_row()
        .items_start()
        .gap(px(radio::LABEL_GAP))
        .pt(px(radio::MARK_OFFSET_Y))
        .px(px(0.0))
        .bg(if palette.high_contrast {
            palette.surface
        } else {
            AdaptiveColor::TRANSPARENT
        })
        .rounded(px(4.0))
        .group_named(radio::GROUP)
}

fn radio_label(label: &'static str, palette: Palette, disabled: Prop<bool>) -> View {
    view().min_w(px(0.0)).flex_shrink(1.0).child(
        text(label)
            .text_size(px(14.0))
            .text_color(move || radio::label_ink(palette, disabled.get()))
            .accessibility_elements_hidden(true),
    )
}

/// A default-size switch. The callback requests the opposite of the supplied value.
pub fn fluent_switch(
    label: &'static str,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let palette = FluentTheme::current().palette;
    let checked = checked.into();
    let disabled = disabled.into();
    nsh_base::switch()
        .accessibility_label(label)
        .checked(checked)
        .disabled(disabled)
        .on_change(move |checked: &bool| change(*checked))
        .min_h(px(32.0))
        .flex_row()
        .items_center()
        .gap_2()
        .px_1()
        .rounded(px(4.0))
        .focus_visible(move |s| focus(s, palette))
        .track_style(move |s| {
            s.w(px(40.0))
                .h(px(20.0))
                .flex_shrink_0()
                .rounded_full()
                .border_1()
                .p(px(2.0))
                .bg(move || {
                    if disabled.get() {
                        palette.disabled_surface
                    } else if checked.get() {
                        palette.action
                    } else {
                        CLEAR
                    }
                })
                .border_color(move || {
                    if disabled.get() {
                        palette.disabled_text
                    } else if checked.get() {
                        palette.action
                    } else {
                        palette.muted
                    }
                })
        })
        .thumb_style(move |s| {
            s.size(px(14.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(move || {
                    if disabled.get() {
                        palette.disabled_text
                    } else if checked.get() {
                        palette.action_text
                    } else {
                        palette.muted
                    }
                })
                .checked(|s| s.translate_x(px(20.0)))
        })
        .child(control_label(label, palette, disabled))
}

fn control_label(label: &'static str, palette: Palette, disabled: Prop<bool>) -> impl IntoElement {
    text(label)
        .text_size(px(14.0))
        .text_color(move || {
            if disabled.get() {
                palette.disabled_text
            } else {
                palette.ink
            }
        })
        .accessibility_elements_hidden(true)
}

const MENU_RADIUS: f32 = 8.0;
const MENU_SHADOW_DEPTH: f32 = 32.0;
const MENU_SHADOW_BLEED: f32 = 32.0;
const MENU_GAP: f32 = 4.0;
// WinUI's FlyoutThemeMinWidth is 96 DIP, inside the presenter border.
const MENU_MIN_CONTENT_WIDTH: f32 = 96.0;
// WinUI MenuPopupThemeTransition: 250 ms reveal, 83 ms linear fade out.
const MENU_OPEN_MS: f32 = 250.0;
const MENU_CLOSE_MS: f32 = 83.0;
const MENU_CLOSED_RATIO: f32 = 0.5;
const CHEVRON_SIZE: f32 = 12.0;
const CHEVRON_GAP: f32 = 8.0;
const CHEVRON_DOWN_ICON: &str = include_str!("../assets/drop-down-chevron.svg");

/// What a drop-down button shows: its own words, or an icon the caller names.
///
/// AnyElement is far larger than a Prop, but it has to stay direct: the
/// variants are consumed as children, and a box would have to be unwrapped at
/// every call site.
#[allow(clippy::large_enum_variant)]
enum DropDownContent {
    Label(Prop<SharedString>),
    Icon(AnyElement),
}

/// A text row in a menu flyout, WinUI's `MenuFlyoutItem`.
pub fn fluent_menu_item(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    select: impl Fn() + 'static,
) -> nsh_base::MenuItemElement {
    let label = label.into();
    menu_item_shell(label, disabled.into(), select)
        .child(text(label).accessibility_elements_hidden(true))
}

/// A menu row with a decorative leading icon. Size the icon for the 16 DIP slot.
/// The label alone supplies the row's accessible name.
pub fn fluent_menu_item_with_icon(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    select: impl Fn() + 'static,
    icon: impl IntoElement,
) -> nsh_base::MenuItemElement {
    let label = label.into();
    menu_item_shell(label, disabled.into(), select)
        // WinUI reserves 28 DIP before the text, including the 16 DIP icon.
        .gap(px(12.0))
        .child(
            view()
                .size(px(16.0))
                .flex_none()
                .items_center()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(icon),
        )
        .child(text(label).accessibility_elements_hidden(true))
}

fn menu_item_shell(
    label: Prop<SharedString>,
    disabled: Prop<bool>,
    select: impl Fn() + 'static,
) -> nsh_base::MenuItemElement {
    let palette = FluentTheme::current().palette;
    menu_item()
        .accessibility_label(Prop::bind(move || Some(label.get())))
        .disabled(disabled)
        .flex_row()
        .items_center()
        .mx(px(4.0))
        .my(px(2.0))
        // MenuFlyoutItemThemePaddingNarrow for desktop input.
        .px(px(11.0))
        .pt(px(4.0))
        .pb(px(5.0))
        .rounded(px(BUTTON_RADIUS))
        .text_size(px(14.0))
        // The 18 DIP line box matches the measured WinUI desktop row on NSH.
        .line_height(px(18.0))
        .text_color(move || {
            if disabled.get() {
                palette.disabled_text
            } else {
                palette.ink
            }
        })
        .hover(move |style| style.bg(palette.subtle_fill_hover))
        .active(move |style| style.bg(palette.subtle_fill_pressed))
        .focus_visible(move |style| focus(style, palette))
        .on_select(select)
}

/// The sliding menu surface, clipped by NSH's popup.
fn menu_surface(
    theme: FluentTheme,
    offset: &impl Animated,
    visible: impl Fn() -> bool + 'static,
    acrylic: Signal<bool>,
    items: impl IntoElement,
) -> nsh_core::element::View {
    let palette = theme.palette;
    let border = if palette.high_contrast { 2.0 } else { 1.0 };
    view()
        .relative()
        .flex_col()
        .min_w(px(MENU_MIN_CONTENT_WIDTH + 2.0 * border))
        .rounded(px(MENU_RADIUS))
        .border(px(border))
        .border_color(palette.flyout_edge())
        // WinUI supplies a separate system backdrop underneath the stroke.
        // In the in-window popup, cover the border box with our material so
        // the translucent stroke composites over blur instead of page text.
        .child(
            view()
                .absolute()
                .left(px(-border))
                .right(px(-border))
                .top(px(-border))
                .bottom(px(-border))
                .rounded(px(MENU_RADIUS))
                .bg(move || {
                    if palette.high_contrast {
                        palette.surface
                    } else if acrylic.get() {
                        CLEAR
                    } else {
                        ACRYLIC_FALLBACK
                    }
                })
                .style_when(move || acrylic.get(), acrylic_style)
                .overflow_hidden()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(when(
                    move || acrylic.get(),
                    || {
                        image(acrylic_texture())
                            .size_full()
                            .object_fit(ResizeMode::Stretch)
                            .pointer_events(PointerEvents::None)
                            .accessibility_elements_hidden(true)
                    },
                )),
        )
        // MenuFlyoutPresenterThemePadding: 0,2,0,2.
        .py(px(2.0))
        // The overlay stays anchored and clips this translated child. Move
        // its contents and border together, without scaling text.
        .bind_translate_y(offset)
        .opacity(move || f32::from(visible() || theme.reduced_motion()))
        .child(items)
}

fn menu_exit(style: StyleRefinement) -> StyleRefinement {
    style
        .opacity(0.0)
        .transition_opacity()
        .duration(MENU_CLOSE_MS)
        .ease_linear()
}

fn menu_shadow(
    theme: FluentTheme,
    placement: Signal<Option<(Placement, Bounds<Points>)>>,
    offset: &impl Animated,
    open: impl Fn() -> bool + 'static,
) -> nsh_core::element::View {
    let pad = MENU_SHADOW_BLEED;
    // Clip the moving shadow on the trigger side. The other three sides
    // leave room for the blur outside the popup's clip.
    view()
        .absolute()
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .style_with(move |style| {
            let Some((side, bounds)) = placement.get() else {
                return style.size_0();
            };
            let top = if side == Placement::Top {
                pad
            } else {
                MENU_GAP
            };
            style
                .left(px(bounds.origin.x.0 - pad))
                .top(px(bounds.origin.y.0 - top))
                .w(px(bounds.size.width.0 + 2.0 * pad))
                .h(px(bounds.size.height.0 + pad + MENU_GAP))
        })
        .style_with(move |style| {
            if open() {
                style
            } else if theme.reduced_motion() {
                style.opacity(0.0)
            } else {
                menu_exit(style)
            }
        })
        .child(
            view()
                .absolute()
                .left(px(pad))
                .style_with(move |style| {
                    let Some((side, bounds)) = placement.get() else {
                        return style.size_0();
                    };
                    let top = if side == Placement::Top {
                        pad
                    } else {
                        MENU_GAP
                    };
                    style
                        .top(px(top))
                        .w(bounds.size.width)
                        .h(bounds.size.height)
                })
                .style_when(true, move |style| {
                    theme
                        .palette
                        .theme_shadow(style.rounded(px(MENU_RADIUS)), MENU_SHADOW_DEPTH)
                })
                .pointer_events(PointerEvents::None)
                .bind_translate_y(offset),
        )
}

fn drop_down_trigger(
    theme: FluentTheme,
    content: DropDownContent,
    name: Prop<Option<SharedString>>,
    disabled: Prop<bool>,
    pressed: Signal<bool>,
    motion: ChevronMotion,
) -> nsh_base::ButtonElement {
    let palette = theme.palette;
    let (chevron_ink, chevron_hot) = if palette.high_contrast {
        (palette.accent_fill_hover, palette.action)
    } else {
        (palette.muted, palette.ink_tertiary)
    };
    let disabled_chevron = format!(
        "group-disabled/{BUTTON_FILL_GROUP}:text-[{}]! dark:group-disabled/{BUTTON_FILL_GROUP}:text-[{}]!",
        palette.disabled_text.light.to_hex(),
        palette.disabled_text.dark.to_hex(),
    );
    let chevron = view()
        .ml(px(CHEVRON_GAP))
        .flex_none()
        .pointer_events(PointerEvents::None)
        .text_color(chevron_ink)
        .group_hover_named(BUTTON_FILL_GROUP, move |style| {
            style.text_color(chevron_hot)
        })
        .group_active_named(BUTTON_FILL_GROUP, move |style| {
            style.text_color(chevron_hot)
        })
        .app_class(Some(disabled_chevron.into()))
        .accessibility_elements_hidden(true)
        .child(
            view()
                .size(px(CHEVRON_SIZE))
                .bind_translate_y(&motion.offset)
                .child(svg(ImageSrc::svg_markup(CHEVRON_DOWN_ICON)).size_full()),
        );

    let trigger = button_shell(theme, ButtonAppearance::Default, disabled, name)
        .flex_row()
        .h(px(32.0))
        .on_press_down(move || pressed.set(true))
        .on_press_up(move || pressed.set(false));
    let trigger = match content {
        DropDownContent::Label(label) => button_padding(trigger).child(button_text(label)),
        DropDownContent::Icon(icon) => trigger.px(px(11.0)).child(
            view()
                .size(px(20.0))
                .flex_none()
                .items_center()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(icon),
        ),
    };
    trigger.child(chevron)
}

#[derive(Clone, PartialEq, Props)]
struct FlyoutButtonSlotProps {
    button: Prop<Option<Slot>>,
    open: Prop<bool>,
    disabled: Prop<bool>,
}

#[derive(Clone, Event)]
enum FlyoutButtonSlotEvent {
    Open,
    KeyboardPress,
}

#[component]
fn FlyoutButtonSlot(
    props: FlyoutButtonSlotProps,
    cx: Scope<FlyoutButtonSlotEvent>,
) -> impl IntoElement {
    let focused = signal(false);
    effect(move || {
        if focused.get() && !props.open.get() && !props.disabled.get() {
            for key in ["down", "up"] {
                on_key_with(
                    key,
                    KeyOptions {
                        when: When::NotEditing,
                        repeat: false,
                        for_focus: true,
                        ..Default::default()
                    },
                    move |_| cx.emit(FlyoutButtonSlotEvent::Open),
                );
            }
        }
    });
    props.button.place(move |button| {
        button
            .accessibility_state(move || AccessibilityState {
                expanded: Some(props.open.get()),
                has_popup: true,
                ..AccessibilityState::default()
            })
            .on_focus(move || focused.set(true))
            .on_blur(move || focused.set(false))
            .when(cfg!(windows), |button| {
                // Windows NSH activates a focused Button on key down without
                // PressDown/PressUp. Observe the key without consuming it.
                button.on_key_down(move |key: &nsh_core::KeyEvent| {
                    if !key.repeat
                        && !key.default_prevented
                        && !key.modifiers.ctrl
                        && !key.modifiers.alt
                        && !key.modifiers.cmd
                        && matches!(key.key.as_str(), "Enter" | " ")
                        && !props.disabled.get_untracked()
                    {
                        cx.emit(FlyoutButtonSlotEvent::KeyboardPress);
                    }
                })
            })
            // Keep secondary clicks on the Button and the popup anchored below it.
            .on_context_menu(|_: &ContextMenuEvent| {})
    })
}

fn drop_down(
    content: DropDownContent,
    name: Prop<Option<SharedString>>,
    disabled: Prop<bool>,
    open: Prop<Option<bool>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let local_open = signal(default_open);
    let is_open = computed(move || open.get().unwrap_or_else(|| local_open.get()));
    let request = stored(Rc::new(on_open_change));
    let change = move |next| {
        if next == is_open.get_untracked() || (next && disabled.get_untracked()) {
            return;
        }
        request.get()(next);
        if open.get_untracked().is_none() {
            local_open.set(next);
        }
    };
    let pressed = signal(false);
    let chevron = ChevronMotion::new(theme, disabled, pressed);
    let focus_ref = element_ref();
    let trigger = drop_down_trigger(theme, content, name, disabled, pressed, chevron)
        .element_ref(&focus_ref)
        .on_press(move || change(!is_open.get_untracked()));
    let trigger = flyout_button_slot()
        .open(is_open)
        .disabled(disabled)
        .on_open(move || change(true))
        .on_keyboard_press(move || {
            if !pressed.get_untracked() {
                chevron.tap();
            }
        })
        .button(trigger);
    anchored_menu(
        theme,
        move || is_open.get(),
        change,
        focus_ref,
        trigger,
        items,
    )
}

/// The app-driven menu popup shared by DropDownButton and SplitButton: the
/// entrance motion, the dismiss shield, the shadow and the focus handoff,
/// around whatever `trigger` the caller places.
///
/// `change` receives every open or close request the popup itself makes — a
/// menu selection or an outside press — so the caller owns the state.
fn anchored_menu(
    theme: FluentTheme,
    is_open: impl Fn() -> bool + Copy + 'static,
    change: impl Fn(bool) + Copy + 'static,
    focus: ElementRef,
    trigger: impl IntoElement,
    items: impl IntoElement,
) -> impl IntoElement {
    let surface_ref = element_ref();
    let was_open = stored(false);
    effect(move || {
        let open = is_open();
        if was_open.replace(open) && !open {
            after_render(move || focus.focus_back(surface_ref));
        }
    });
    let offset = animated_value(0.0);
    let placement = signal(None);
    let positioned = move || placement.get().is_some();
    let acrylic = signal(!theme.palette.high_contrast && transparency_enabled());
    let generation = stored(0_u64);
    effect(move || {
        if theme.reduced_motion() {
            // Cancel an in-flight entrance if the system preference changes.
            generation.replace(generation.get().wrapping_add(1));
            offset.set(0.0);
        }
    });
    // The native ContextMenu focuses its first enabled item on an app-driven
    // opening. The Button supplies activation and the expanded state.
    let mut menu = context_menu()
        .disabled(true)
        .popup_style(|style| style.rounded(px(MENU_RADIUS)));
    if !theme.app_reduced_motion() {
        menu = menu.popup_ending_style(menu_exit);
    }
    let menu = menu
        .on_position(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::Position(side, bounds, _) = event {
                let first_position = placement.get_untracked().is_none();
                if first_position {
                    acrylic.set(!theme.palette.high_contrast && transparency_enabled());
                }
                if first_position && !theme.reduced_motion() {
                    // Measure the actual placed viewport, including a possible
                    // flip above the trigger. The first visible frame is offset.
                    let direction = if *side == Placement::Top { 1.0 } else { -1.0 };
                    offset.set(direction * bounds.size.height.0 * MENU_CLOSED_RATIO);
                    let id = generation.get();
                    request_animation_frame(move |_| {
                        if generation.get() == id {
                            offset.timing(0.0, MENU_OPEN_MS, Easing::Bezier(0.0, 0.0, 0.0, 1.0));
                        }
                    });
                }
                placement.set(Some((*side, *bounds)));
            }
        })
        .on_close(move || {
            generation.replace(generation.get().wrapping_add(1));
            offset.set(0.0);
            placement.set(None);
        })
        .open(move || Some(is_open()))
        .offset(px(MENU_GAP))
        // A geometry-only sibling, not an ancestor of the real trigger.
        // NSH's ContextMenu can cancel descendant touch presses on hold even
        // with disabled(true). This anchor cannot receive those touches.
        .trigger(
            view()
                .size_full()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(false, _) = event {
                change(false);
            }
        })
        .child(menu_surface(theme, &offset, positioned, acrylic, items).element_ref(&surface_ref));

    // Mount the transparent hit target below the menu so NSH's native
    // outside-press listener can dismiss it without activating the page.
    view()
        .child(when(
            move || is_open() || positioned(),
            move || {
                overlay()
                    .pointer_events(move || {
                        if is_open() {
                            PointerEvents::Auto
                        } else {
                            PointerEvents::None
                        }
                    })
                    .inset_0()
                    .focusable(false)
                    .accessibility_elements_hidden(true)
                    .on_context_menu(|_: &ContextMenuEvent| {})
                    .on_press(|| {})
                    .when(!theme.palette.high_contrast, move |shield| {
                        shield.child(menu_shadow(theme, placement, &offset, is_open))
                    })
            },
        ))
        .relative()
        .child(
            view()
                .absolute()
                .inset_0()
                .pointer_events(PointerEvents::BoxNone)
                .child(menu.size_full().pointer_events(PointerEvents::BoxNone)),
        )
        .child(trigger)
}

/// A button that opens a menu flyout, WinUI's `DropDownButton` with a label.
///
/// `label` is both the visible text and the accessible name. `open` is the
/// controlled value: `None` lets the button keep its own state, while `Some`
/// sends every request — a click, a key, a menu item, assistive technology —
/// to `on_open_change` before anything becomes visible. `items` is the menu
/// content, usually a column of [`fluent_menu_item`] rows.
pub fn fluent_drop_down_button(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let label = label.into();
    let name = Prop::bind(move || Some(label.get()));
    drop_down(
        DropDownContent::Label(label),
        name,
        disabled.into(),
        open.into(),
        default_open,
        on_open_change,
        items,
    )
}

/// A button that opens a menu flyout and shows only an icon.
///
/// `accessibility_label` names the button. The icon factory supplies the
/// decorative content, which is hidden from assistive technology along with
/// the chevron.
pub fn fluent_drop_down_icon_button(
    accessibility_label: impl Into<Prop<SharedString>>,
    icon: impl Fn() -> AnyElement + 'static,
    disabled: impl Into<Prop<bool>>,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let label = accessibility_label.into();
    let name = Prop::bind(move || Some(label.get()));
    drop_down(
        DropDownContent::Icon(icon()),
        name,
        disabled.into(),
        open.into(),
        default_open,
        on_open_change,
        items,
    )
}

fn link_text(label: Prop<SharedString>) -> nsh_core::element::Text {
    text(label)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(14.0))
        .accessibility_elements_hidden(true)
}

fn hyperlink_fill(theme: FluentTheme) -> impl IntoElement {
    let palette = theme.palette;
    // WinUI keeps the foreground discrete and transitions only the fill layer.
    // A disabled link has no hover or pressed fill even when it is under the pointer.
    let disabled_background = format!(
        "group-disabled/{LINK_GROUP}:bg-[{}]! dark:group-disabled/{LINK_GROUP}:bg-[{}]!",
        CLEAR.light.to_hex(),
        CLEAR.dark.to_hex(),
    );
    view()
        .absolute()
        .inset_0()
        .rounded(px(BUTTON_RADIUS - 1.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(CLEAR)
        .group_hover_named(LINK_GROUP, move |style| style.bg(palette.subtle_fill_hover))
        .group_active_named(LINK_GROUP, move |style| {
            style.bg(palette.subtle_fill_pressed)
        })
        .app_class(Some(disabled_background.into()))
        .transition_colors()
        .duration(move || {
            if theme.reduced_motion() {
                0.0
            } else {
                FILL_TRANSITION_MS
            }
        })
        .ease_linear()
}

fn activation_key(event: &KeyEvent) -> Option<Key> {
    match event.key.as_str() {
        "Enter" => Some(Key::Enter),
        " " => Some(Key::Char(' ')),
        _ => None,
    }
}

fn button_activation_keys() -> impl Iterator<Item = Keystroke> {
    [Key::Enter, Key::Char(' ')].into_iter().flat_map(|key| {
        [false, true].map(move |shift| Keystroke {
            key,
            modifiers: Modifiers {
                shift,
                ..Default::default()
            },
        })
    })
}

fn hyperlink_shell(
    accessibility_label: Prop<Option<SharedString>>,
    href: Prop<Option<SharedString>>,
    disabled: Prop<bool>,
    press: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl Element + Styled {
    let theme = FluentTheme::current();
    let palette = theme.palette;
    let [rest, hover, pressed, inactive] = theme.hyperlink_foregrounds();
    let pending_key = signal(None::<Key>);
    effect(move || {
        if disabled.get() {
            pending_key.set(None);
        }
    });
    let activate = Rc::new(move || {
        // A pointer release can arrive after the control became disabled.
        if disabled.get_untracked() {
            return;
        }
        press();
        if let Some(href) = href.get_untracked() {
            drop(open_url(href.to_string()));
        }
    });
    let activate_on_release = Rc::clone(&activate);
    let activation_keys = button_activation_keys();

    // Use the same native pressable view as NSH Link. Key capture must be
    // installed on the mounted view alongside its native press listener.
    view()
        .disabled(disabled)
        .style_when(
            move || !disabled.get(),
            |style| style.cursor(Cursor::Pointer),
        )
        .role(AccessibilityRole::Link)
        .optional_label(accessibility_label)
        .on_press(move || activate())
        .relative()
        .group_named(LINK_GROUP)
        .min_h(px(32.0))
        .px(px(11.0))
        .pt(px(5.0))
        .pb(px(6.0))
        .rounded(px(BUTTON_RADIUS))
        .border_1()
        .border_color(CLEAR)
        .text_color(rest)
        .hover(move |style| style.text_color(hover))
        .active(move |style| style.text_color(pressed))
        .focus_visible(move |style| focus(style, palette))
        .disabled_style(move |style| style.text_color(inactive))
        .when(!palette.high_contrast, |link| {
            link.child(hyperlink_fill(theme))
        })
        .child(content)
        .capture_keys(KeyCapture::keys(activation_keys))
        .on_key_down(move |event: &KeyEvent| {
            if event.default_prevented
                && !event.repeat
                && pending_key.get_untracked().is_none()
                && !disabled.get_untracked()
                && let Some(key) = activation_key(event)
            {
                pending_key.set(Some(key));
            }
        })
        .on_key_up(move |event: &KeyEvent| {
            if let Some(key) = activation_key(event)
                && pending_key.get_untracked() == Some(key)
            {
                pending_key.set(None);
                activate_on_release();
            }
        })
        .on_blur(move || pending_key.set(None))
}

/// A hyperlink that looks and measures like WinUI's `HyperlinkButton`.
///
/// `label` is both the visible text and the accessible name. `href` is the single
/// destination, and `None` makes activation run only `press`. Enter and Space
/// activate once on release. The callback runs before the shell opens the URL.
pub fn fluent_hyperlink(
    label: impl Into<Prop<SharedString>>,
    href: impl Into<Prop<Option<SharedString>>>,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
) -> impl Element + Styled {
    let label = label.into();
    hyperlink_shell(
        Prop::bind(move || Some(label.get())),
        href.into(),
        disabled.into(),
        press,
        link_text(label),
    )
}

/// A hyperlink with custom content, for an icon or a label with an icon.
///
/// Supply the accessible name and use the `content` for the link's visuals.
/// The destination and activation follow the same rules as [`fluent_hyperlink`].
pub fn fluent_hyperlink_with(
    accessibility_label: impl Into<Prop<SharedString>>,
    href: impl Into<Prop<Option<SharedString>>>,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl Element + Styled {
    let label = accessibility_label.into();
    hyperlink_shell(
        Prop::bind(move || Some(label.get())),
        href.into(),
        disabled.into(),
        press,
        content,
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
