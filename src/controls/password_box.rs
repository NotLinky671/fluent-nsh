//! WinUI's `PasswordBox`: a single-line field whose text is masked by
//! default, with the built-in press-and-hold reveal behavior.
//!
//! Like the rest of Fluent's controlled text fields, the caller owns the
//! password. A user edit proposes its new text through `change`; writing that
//! text back to the signal keeps it. `Password` is deliberately held in the
//! ordinary `String` signal used by the rest of the library rather than a
//! custom secret buffer. See `docs/controls/password-box.md` for the security
//! boundary and the other known deviations from WinUI.

use std::rc::Rc;

use super::text_field::{FIELD_HEIGHT, FIELD_RADIUS, fluent_glyph, text_field};
use nsh_core::element::after_render;
use nsh_core::element::{ImageSrc, input, text as text_label};
use nsh_core::prelude::*;

use crate::theme::{FluentTheme, Palette};

/// `TextControlThemeMinHeight` above the field.
const MIN_WIDTH: f32 = 64.0;
/// `PasswordBoxTopHeaderMargin` bottom.
const HEADER_GAP: f32 = 8.0;
/// `PasswordBox`'s reveal button column.
const REVEAL_WIDTH: f32 = 30.0;
/// `TextControlThemePadding` right.
const TEXT_INSET: f32 = 6.0;
/// The template gives the reveal button a 30 DIP column; the field's own
/// input still keeps the TextControlThemePadding right inset.
const REVEAL_INSET: f32 = TEXT_INSET + REVEAL_WIDTH;
/// The UI's default font size, used by WinUI's `width > 5em` reveal rule.
const DEFAULT_FONT_SIZE: f32 = 14.0;
/// One reveal glyph column under the default font size.
const REVEAL_MIN_WIDTH: f32 = 5.0 * DEFAULT_FONT_SIZE;
const REVEAL_GLYPH_SIZE: f32 = 12.0;
const REVEAL_GROUP: &str = "fluent-password-box-reveal";

/// WinUI `PasswordRevealMode`: when the password may be shown as plain text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PasswordRevealMode {
    /// Show the reveal button while the field has focus and text, and reveal
    /// the password only while the button is held.
    #[default]
    Peek,
    /// Always mask the password and omit the reveal button.
    Hidden,
    /// Always show the password as plain text and omit the reveal button.
    Visible,
}

/// The WinUI `PasswordBox` properties beyond `Header` and `Password`.
///
/// Every setting is a [`Prop`], so it can be pinned or follow a signal.
#[derive(Clone, Copy, Debug)]
pub struct PasswordBoxSettings {
    /// `PlaceholderText`: shown whenever the password is empty.
    pub placeholder: Prop<SharedString>,
    /// `PasswordRevealMode`. Defaults to [`PasswordRevealMode::Peek`].
    pub reveal_mode: Prop<PasswordRevealMode>,
    /// `MaxLength`: the number of Unicode scalar values the editor accepts.
    /// Zero (the default) means unlimited, matching WinUI's use of zero for
    /// the unset value.
    pub max_length: Prop<u32>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
}

impl Default for PasswordBoxSettings {
    fn default() -> Self {
        Self {
            placeholder: Prop::from(SharedString::from("")),
            reveal_mode: Prop::from(PasswordRevealMode::Peek),
            max_length: Prop::from(0),
            disabled: Prop::from(false),
        }
    }
}

impl PasswordBoxSettings {
    /// WinUI's defaults: an empty placeholder, peek-on-hold reveal, no length
    /// limit and an enabled field.
    pub fn new() -> Self {
        Self::default()
    }

    /// `PlaceholderText`.
    pub fn placeholder(mut self, placeholder: impl Into<Prop<SharedString>>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// `PasswordRevealMode`.
    pub fn reveal_mode(mut self, mode: impl Into<Prop<PasswordRevealMode>>) -> Self {
        self.reveal_mode = mode.into();
        self
    }

    /// `MaxLength`; zero means unlimited.
    pub fn max_length(mut self, max_length: impl Into<Prop<u32>>) -> Self {
        self.max_length = max_length.into();
        self
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

/// A WinUI `PasswordBox` whose text is held by the caller.
///
/// `header` is the label above the field (`None` or an empty string hides
/// it). `password` is the live text; `change` receives each user edit and the
/// caller writes accepted text back to that signal. Rejected proposals are
/// redrawn from the signal. Programmatic signal writes update the editor
/// without invoking `change`.
///
/// The editor is masked by default. [`PasswordRevealMode::Peek`] adds the
/// reveal button while the field is focused, non-empty and wider than five
/// times the 14 DIP default font size (70 DIP); holding the button shows the
/// password, and releasing, blurring, emptying the field or leaving Peek masks
/// it again. [`PasswordRevealMode::Hidden`] never reveals it, while
/// [`PasswordRevealMode::Visible`] shows it as ordinary text.
///
/// The caller-supplied signal contains the password in ordinary memory. NSH's
/// native editor masks its own rendering, but this control does not provide
/// a secure allocator or claim to erase Rust `String` buffers on drop.
pub fn fluent_password_box(
    header: impl Into<Prop<Option<SharedString>>>,
    password: Signal<String>,
    settings: PasswordBoxSettings,
    change: impl Fn(SharedString) + 'static,
) -> View {
    let theme = FluentTheme::current();
    let p = theme.palette;
    let header = header.into();
    let change = stored(Rc::new(change) as Rc<dyn Fn(SharedString)>);

    let focused = signal(false);
    let has_space = signal(false);
    let pressed = signal(false);
    let a11y_revealed = signal(false);
    // The caller's signal is authoritative, but a proposed edit must be drawn
    // before the answer arrives. If the caller rejects it, clearing the draft
    // after this frame redraws the signal's old value.
    let draft = signal(None::<String>);
    let anchor = element_ref();

    let shown = move || draft.get().unwrap_or_else(|| password.get());
    let can_reveal = move || {
        reveal_available(
            settings.reveal_mode.get(),
            focused.get(),
            has_space.get(),
            settings.disabled.get(),
            !shown().is_empty(),
        )
    };
    let reveal_visible = move || can_reveal();
    let masks_text = move || {
        password_is_masked(
            settings.reveal_mode.get(),
            pressed.get(),
            a11y_revealed.get(),
            can_reveal(),
        )
    };

    // A reveal is only valid while its trigger remains available. This also
    // clears a held button when blur, disabling, emptying or a mode change
    // unmounts it before its own release arrives.
    effect(move || {
        if !can_reveal() {
            pressed.set(false);
            a11y_revealed.set(false);
        }
    });

    let input = input()
        .element_ref(&anchor)
        .h_full()
        .w_full()
        .pl(px(10.0))
        .border(px(0.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .text_size(px(DEFAULT_FONT_SIZE))
        .text_color(move || {
            if settings.disabled.get() {
                p.disabled_text
            } else {
                p.ink
            }
        })
        .placeholder_color(move || {
            if settings.disabled.get() {
                color(p.disabled_text)
            } else {
                color(p.muted)
            }
        })
        .caret_color(move || color(p.ink))
        .selection_color(move || color(p.focus))
        .value(shown)
        .placeholder(move || settings.placeholder.get().to_string())
        .masked(masks_text)
        .max_length(move || effective_max_length(settings.max_length.get()))
        .label(move || {
            accessible_label(
                header.get().as_deref(),
                &settings.placeholder.get_untracked(),
            )
        })
        .focusable(move || !settings.disabled.get())
        .disabled(move || settings.disabled.get())
        .on_change(move |text: &str| {
            if settings.disabled.get_untracked() || text == shown() {
                return;
            }
            let next = text.to_owned();
            draft.set(Some(next.clone()));
            (change.get())(next.into());
            after_render(move || {
                draft.try_set(None);
            });
        })
        .on_focus(move || {
            if settings.disabled.get_untracked() {
                anchor.blur();
                return;
            }
            focused.set(true);
        })
        .on_blur(move || {
            focused.set(false);
            pressed.set(false);
            a11y_revealed.set(false);
        });

    let field = text_field(
        p,
        input,
        shown,
        focused,
        settings.disabled,
        move || {
            if reveal_visible() {
                REVEAL_INSET
            } else {
                TEXT_INSET
            }
        },
        || false,
    );

    let reveal = when(reveal_visible, move || {
        reveal_button(p, pressed, a11y_revealed)
    });
    let header_element = when(
        move || header.get().is_some_and(|text| !text.is_empty()),
        move || {
            text_label(move || header.get().unwrap_or_default())
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || {
                    if settings.disabled.get() {
                        p.disabled_text
                    } else {
                        p.ink
                    }
                })
        },
    );

    let field = field.child(reveal);
    view()
        .flex_col()
        .w_full()
        .min_w(px(MIN_WIDTH))
        .gap(px(HEADER_GAP))
        .on_layout(move |bounds: &Bounds<Points>| {
            has_space.set(has_reveal_space(bounds.size.width.0))
        })
        .child(header_element)
        .child(field)
}

fn accessible_label(header: Option<&str>, placeholder: &str) -> SharedString {
    match header {
        Some(header) if !header.is_empty() => header.to_owned().into(),
        _ => placeholder.to_owned().into(),
    }
}

/// WinUI's zero `MaxLength` means unset; NSH spells that `u32::MAX`.
fn effective_max_length(limit: u32) -> u32 {
    if limit == 0 { u32::MAX } else { limit }
}

/// WinUI shows the reveal button only when the field is wider than `5em`.
fn has_reveal_space(width: f32) -> bool {
    width > REVEAL_MIN_WIDTH
}

/// The template's Peek button is available only for an enabled, focused,
/// non-empty field with room for its column. Hidden and Visible never show it.
fn reveal_available(
    mode: PasswordRevealMode,
    focused: bool,
    has_space: bool,
    disabled: bool,
    non_empty: bool,
) -> bool {
    mode == PasswordRevealMode::Peek && focused && has_space && !disabled && non_empty
}

/// Whether the native editor paints password bullets. A Peek reveal needs an
/// available button and either a held pointer or an assistive toggle.
fn password_is_masked(
    mode: PasswordRevealMode,
    pressed: bool,
    a11y_revealed: bool,
    can_reveal: bool,
) -> bool {
    match mode {
        PasswordRevealMode::Hidden => true,
        PasswordRevealMode::Visible => false,
        PasswordRevealMode::Peek => !(can_reveal && (pressed || a11y_revealed)),
    }
}

/// The template's 30 DIP, non-tab-stop reveal button. Its underlay and glyph
/// change immediately with pointer state (the PasswordBox template has no
/// visual transitions). The hit target itself takes no keyboard focus, so
/// holding it does not move the caret or its selection out of the editor.
fn reveal_button(p: Palette, pressed: Signal<bool>, a11y_revealed: Signal<bool>) -> View {
    let label = move || {
        if pressed.get() || a11y_revealed.get() {
            SharedString::from("Hide password")
        } else {
            SharedString::from("Show password")
        }
    };
    let icon = fluent_glyph("eye").unwrap_or_else(|| {
        ImageSrc::svg_markup(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"12\" height=\"12\" viewBox=\"0 0 12 12\"><path fill=\"currentColor\" d=\"M6 2.5C3.4 2.5 1.2 4.1.3 6c.9 1.9 3.1 3.5 5.7 3.5s4.8-1.6 5.7-3.5C10.8 4.1 8.6 2.5 6 2.5Zm0 5.2A1.7 1.7 0 1 1 6 4.3a1.7 1.7 0 0 1 0 3.4Z\"/></svg>",
        )
    });
    view()
        .absolute()
        .right(px(0.0))
        .top(px(0.0))
        .w(px(REVEAL_WIDTH))
        .h(px(FIELD_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .group_named(REVEAL_GROUP)
        .focusable(false)
        .role(AccessibilityRole::Button)
        .label(label)
        .on_press_down(move |_: &PressEvent| {
            // A physical hold is independent of the assistive toggle. Leave
            // the persistent preview when the same button is pressed directly.
            a11y_revealed.set(false);
            pressed.set(true);
        })
        .on_press_up(move |_: &PressEvent| pressed.set(false))
        // A pointer click is already handled by press/release. An assistive
        // invoke has no pointer position (`clicks == 0`), so let it toggle a
        // persistent preview until invoked again or the field stops revealing.
        .on_press(move |event: &PressEvent| {
            if event.clicks == 0 {
                a11y_revealed.set(!a11y_revealed.get_untracked());
            }
        })
        .child(
            view()
                .absolute()
                // The template places the inner button in a 30 × 32 column
                // with Margin="0,4,4,4": 26 × 24, inset right/bottom from the
                // field's edge. Keep the glyph centred in that surface.
                .left(px(0.0))
                .top(px(4.0))
                .right(px(4.0))
                .bottom(px(4.0))
                .rounded(px(FIELD_RADIUS))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .group_hover_named(REVEAL_GROUP, move |style| {
                    style.bg(move || {
                        if pressed.get() || a11y_revealed.get() {
                            p.subtle_fill_pressed
                        } else {
                            p.subtle_fill_hover
                        }
                    })
                })
                .group_active_named(REVEAL_GROUP, move |style| {
                    style.bg(move || p.subtle_fill_pressed)
                }),
        )
        .child(
            svg(icon)
                .size(px(REVEAL_GLYPH_SIZE))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .text_color(move || {
                    if pressed.get() {
                        p.ink_tertiary
                    } else {
                        p.muted
                    }
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_max_length_is_unlimited_and_positive_limits_pass_through() {
        assert_eq!(effective_max_length(0), u32::MAX);
        assert_eq!(effective_max_length(1), 1);
        assert_eq!(effective_max_length(8), 8);
        assert_eq!(effective_max_length(u32::MAX), u32::MAX);
    }

    #[test]
    fn reveal_needs_strictly_more_than_five_default_font_ems() {
        assert!(!has_reveal_space(70.0));
        assert!(has_reveal_space(f32::from_bits(70.0_f32.to_bits() + 1)));
        assert!(!has_reveal_space(64.0));
        assert!(has_reveal_space(280.0));
    }

    #[test]
    fn peek_button_requires_every_precondition_and_other_modes_omit_it() {
        assert!(reveal_available(
            PasswordRevealMode::Peek,
            true,
            true,
            false,
            true
        ));
        for (focused, space, disabled, non_empty) in [
            (false, true, false, true),
            (true, false, false, true),
            (true, true, true, true),
            (true, true, false, false),
        ] {
            assert!(!reveal_available(
                PasswordRevealMode::Peek,
                focused,
                space,
                disabled,
                non_empty
            ));
        }
        for mode in [PasswordRevealMode::Hidden, PasswordRevealMode::Visible] {
            assert!(!reveal_available(mode, true, true, false, true));
        }
    }

    #[test]
    fn reveal_modes_and_triggers_control_the_mask_and_invalid_reveals_mask() {
        for (mode, pressed, a11y, available) in [
            (PasswordRevealMode::Hidden, true, true, true),
            (PasswordRevealMode::Hidden, false, true, false),
        ] {
            assert!(password_is_masked(mode, pressed, a11y, available));
        }
        for (pressed, a11y, available) in [(true, false, false), (false, true, false)] {
            assert!(!password_is_masked(
                PasswordRevealMode::Visible,
                pressed,
                a11y,
                available
            ));
        }
        for (pressed, a11y) in [(false, false), (true, false), (false, true), (true, true)] {
            assert!(password_is_masked(
                PasswordRevealMode::Peek,
                pressed,
                a11y,
                false
            ));
        }
        assert!(password_is_masked(
            PasswordRevealMode::Peek,
            false,
            false,
            true
        ));
        for (pressed, a11y) in [(true, false), (false, true), (true, true)] {
            assert!(!password_is_masked(
                PasswordRevealMode::Peek,
                pressed,
                a11y,
                true
            ));
        }
    }

    #[test]
    fn header_names_the_editor_and_an_absent_header_falls_back_to_placeholder() {
        assert_eq!(
            accessible_label(Some("New password"), "Enter a password").as_ref(),
            "New password"
        );
        assert_eq!(
            accessible_label(Some(""), "Enter a password").as_ref(),
            "Enter a password"
        );
        assert_eq!(
            accessible_label(None, "Enter a password").as_ref(),
            "Enter a password"
        );
        assert_eq!(accessible_label(None, "").as_ref(), "");
    }
}
