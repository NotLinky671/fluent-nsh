//! Native button builders and the chrome shared with repeat and drop-down buttons.

mod repeat;
mod toggle;

use nsh_core::{element::StyleRefinement, prelude::*};

pub use self::repeat::{
    REPEAT_DELAY_MS, REPEAT_INTERVAL_MS, fluent_repeat_button, fluent_repeat_button_with,
};
pub use self::toggle::{
    fluent_toggle_button, fluent_toggle_button_with, fluent_toggle_icon_button,
};
use super::{CLEAR, interaction::focus};
use crate::theme::{FluentTheme, Palette};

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

pub(super) const FILL_TRANSITION_MS: f32 = 83.0;
pub(super) const BUTTON_RADIUS: f32 = 4.0;
pub(super) const BUTTON_FILL_GROUP: &str = "fluent-button-fill";

// WinUI's elevation brushes are one vertical gradient whose light dictionary
// flips with `ScaleTransform ScaleY="-1"` and whose dark dictionary does not,
// so the strong edge sits on the bottom in light and on the top in dark. The pair
// is folded into one constant per side: a `dark` override could not also let a
// pressed toggle collapse both sides to the soft colour.
pub(super) const TOGGLE_EDGE_TOP: AdaptiveColor = AdaptiveColor {
    light: Palette::CONTROL_EDGE.light,
    dark: Palette::CONTROL_EDGE_STRONG.dark,
};
pub(super) const TOGGLE_EDGE_BOTTOM: AdaptiveColor = AdaptiveColor {
    light: Palette::CONTROL_EDGE_STRONG.light,
    dark: Palette::CONTROL_EDGE.dark,
};

/// A text button with a constant or reactive label shared by its text and accessible name.
/// Native NSH owns pointer and keyboard activation.
///
/// Button and toggle builders can be styled directly before adding them to a row.
///
/// ```no_run
/// use fluent_nsh::controls::{ButtonAppearance, fluent_button, fluent_toggle_button};
/// use nsh_core::prelude::*;
///
/// let pinned = signal(false);
/// let save: nsh_base::ButtonElement =
///     fluent_button("Save", ButtonAppearance::Accent, false, || {}).min_w(px(96.0));
/// let pin: nsh_base::ToggleElement =
///     fluent_toggle_button("Pin", pinned, false, move |on| pinned.set(on)).min_w(px(96.0));
/// let row = view().flex_row().child(save).child(pin);
/// ```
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
pub(super) fn button_padding<T: Styled>(button: T) -> T {
    button.px(px(11.0)).pt(px(5.0)).pb(px(6.0))
}

pub(super) fn button_text(label: Prop<SharedString>) -> nsh_core::element::Text {
    text(label)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(14.0))
        .accessibility_elements_hidden(true)
}

// Regular and drop-down buttons share the native Button shell.
pub(super) fn button_shell(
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
