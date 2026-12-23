//! WinUI's `PasswordBox`: a single-line field whose text is masked by
//! default, with the built-in press-and-hold reveal behavior.
//!
//! Like the rest of Fluent's controlled text fields, the caller owns the
//! password. A user edit proposes its new text through `change`; writing that
//! text back to the signal keeps it. `Password` is deliberately held in the
//! ordinary `String` signal used by the rest of the library rather than a
//! custom secret buffer. See `docs/controls/password-box.md` for the security
//! boundary and the other known deviations from WinUI.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use super::text_field::{
    FIELD_GROUP, FIELD_HEIGHT, FIELD_RADIUS, FieldText, fluent_glyph, text_field,
};
use nsh_core::element::after_render;
use nsh_core::element::desktop::current_window;
use nsh_core::element::{ImageSrc, Selection, input, text as text_label};
use nsh_core::keymap::{OverFocused, When};
use nsh_core::prelude::*;
use nsh_core::time;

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
/// times the 14 DIP default font size (70 DIP). The field must first be
/// cleared and typed into again after taking focus: an existing password,
/// including one written to the signal programmatically, is not revealable
/// until the user re-enters it. A synchronous write to `password` made from
/// inside `change` is the caller accepting that edit and keeps an existing
/// reveal grant. Any other programmatic replacement of a non-empty password
/// withdraws the grant, cancels an active peek and requires the user to clear
/// and retype before revealing again. Holding the button or `Alt+F8` shows the
/// password; releasing, blurring, emptying the field or leaving Peek masks it
/// again. [`PasswordRevealMode::Hidden`] never reveals it, while
/// [`PasswordRevealMode::Visible`] shows it as ordinary text.
///
/// The caller-supplied signal contains the password in ordinary memory. NSH's
/// native editor masks its own rendering, but this control does not provide
/// a secure allocator or claim to erase Rust `String` buffers on drop. During
/// Peek reveal a non-interactive, accessibility-hidden native input paints the
/// plain text over the masked editor; the focused masked editor remains the
/// only password control exposed to UI Automation and the clipboard.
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
    let key_revealed = signal(false);
    let reveal_eligible = signal(false);
    let selection = signal((0u32, 0u32));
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
            reveal_eligible.get(),
        )
    };
    let reveal_visible = move || can_reveal();
    let primary_masked = move || {
        matches!(
            settings.reveal_mode.get(),
            PasswordRevealMode::Hidden | PasswordRevealMode::Peek
        )
    };
    let plaintext_preview = move || {
        reveal_shows_plaintext(
            settings.reveal_mode.get(),
            can_reveal(),
            pressed.get(),
            a11y_revealed.get(),
            key_revealed.get(),
        )
    };
    let right_inset = move || {
        if reveal_visible() {
            REVEAL_INSET
        } else {
            TEXT_INSET
        }
    };

    // A reveal is only valid while its trigger remains available. This also
    // clears a held button when blur, disabling, emptying or a mode change
    // unmounts it before its own release arrives.
    effect(move || {
        if !can_reveal() {
            pressed.set(false);
            a11y_revealed.set(false);
            key_revealed.set(false);
        }
    });
    // Clearing is the reset WinUI requires before a password can be revealed.
    // Observe the effective (possibly draft) value: a rejected proposal returns
    // to an empty caller-owned password without arming the reveal button.
    effect(move || {
        if shown().is_empty() {
            reveal_eligible.set(false);
        }
    });
    let reveal_eligibility = RevealEligibility::new(password, reveal_eligible);

    // Key bindings in NSH deliver the press, not its release. Alt is a system
    // modifier: poll the physical chord only while it is held, then cancel the
    // task as soon as the chord, eligibility, focus or window goes away.
    let key_timer = stored(None::<Spawned<()>>);
    let key_owner = Owner::current();
    let stop_key = move || {
        key_revealed.set(false);
        if let Some(task) = key_timer.replace(None) {
            task.cancel();
        }
    };
    current_window().on_focus_change(move |focused| {
        if !focused {
            stop_key();
        }
    });
    let start_key_reveal = move || {
        if !can_reveal() || key_revealed.get_untracked() || !shortcut_keys_held() {
            return;
        }
        key_revealed.set(true);
        if let Some(task) = key_timer.replace(None) {
            task.cancel();
        }
        let task = key_owner.run(|| {
            spawn(async move {
                loop {
                    timer_until(time::now() + Duration::from_millis(16)).await;
                    if !key_revealed.get_untracked() {
                        break;
                    }
                    if !shortcut_keys_held() {
                        key_revealed.set(false);
                        break;
                    }
                }
            })
        });
        key_timer.replace(Some(task));
    };
    effect(move || {
        if !focused.get() || !can_reveal() {
            return;
        }
        on_key_with(
            "Alt+F8",
            KeyOptions {
                when: When::Always,
                over_focused: OverFocused::Always,
                ..KeyOptions::default()
            },
            move |_| start_key_reveal(),
        );
    });

    let primary = input()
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
        .masked(primary_masked)
        .max_length(move || effective_max_length(settings.max_length.get()))
        .label(move || accessible_label(header.get().as_deref(), &settings.placeholder.get()))
        .focusable(move || !settings.disabled.get())
        .disabled(move || settings.disabled.get())
        .on_selection_change(move |selected: &Selection| {
            selection.set((selected.start, selected.end));
        })
        .on_change(move |text: &str| {
            if settings.disabled.get_untracked() || text == shown() {
                return;
            }
            let was_empty = shown().is_empty();
            let next = text.to_owned();
            draft.set(Some(next.clone()));
            reveal_eligible.set(eligibility_after_edit(
                reveal_eligible.get_untracked(),
                was_empty,
                text,
            ));
            // Like WinUI, editing a Peek preview hides it unless the pointer
            // is physically holding the reveal button down.
            if !pressed.get_untracked() {
                a11y_revealed.set(false);
                key_revealed.set(false);
            }
            reveal_eligibility.run_writeback(|| (change.get())(next.into()));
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
            reveal_eligible.set(false);
            pressed.set(false);
            a11y_revealed.set(false);
            key_revealed.set(false);
        })
        .on_blur(move || {
            focused.set(false);
            reveal_eligible.set(false);
            pressed.set(false);
            a11y_revealed.set(false);
            stop_key();
        });
    let plaintext = when(plaintext_preview, move || {
        input()
            .absolute()
            .left(px(1.0))
            .right(px(1.0))
            .top(px(1.0))
            .bottom(px(1.0))
            .pl(px(10.0))
            .pr(move || px(right_inset()))
            .border(px(0.0))
            .rounded(px(FIELD_RADIUS - 1.0))
            .bg(move || {
                if settings.disabled.get() {
                    p.control_fill_disabled
                } else if focused.get() {
                    p.surface
                } else {
                    p.control_fill
                }
            })
            .group_hover_named(FIELD_GROUP, move |style| {
                style.bg(move || {
                    if settings.disabled.get() {
                        p.control_fill_disabled
                    } else if focused.get() {
                        p.surface
                    } else {
                        p.control_fill_hover
                    }
                })
            })
            .text_size(px(DEFAULT_FONT_SIZE))
            .text_color(move || {
                if settings.disabled.get() {
                    p.disabled_text
                } else if focused.get()
                    && selection.get().0 == 0
                    && selection.get().1 > 0
                    && selection.get().1 as usize == shown().encode_utf16().count()
                {
                    p.on_accent
                } else {
                    p.ink
                }
            })
            .caret_color(move || color(p.ink))
            .selection_color(move || color(p.focus))
            .value(shown)
            .selected_range(selection)
            .readonly(true)
            .focusable(false)
            .caret(false)
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
    });

    let field = text_field(
        p,
        primary,
        shown,
        focused,
        signal(false),
        settings.disabled,
        right_inset,
        || false,
        Some(plaintext.into_element()),
        FieldText::default(),
        false,
    );

    let reveal = when(reveal_visible, move || {
        reveal_button(p, pressed, a11y_revealed, key_revealed)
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
/// non-empty field that is eligible for another reveal and has room for its
/// column. Hidden and Visible never show it.
fn reveal_available(
    mode: PasswordRevealMode,
    focused: bool,
    has_space: bool,
    disabled: bool,
    non_empty: bool,
    eligible: bool,
) -> bool {
    mode == PasswordRevealMode::Peek && focused && has_space && !disabled && non_empty && eligible
}

/// Clearing withdraws reveal eligibility. Editing from empty to non-empty is
/// the one user action that grants it; writing a password into an already
/// non-empty field or editing an existing password does not.
fn eligibility_after_edit(eligible: bool, was_empty: bool, next: &str) -> bool {
    if next.is_empty() {
        false
    } else if was_empty {
        true
    } else {
        eligible
    }
}

/// Compares successive caller-owned password values. A non-empty change is a
/// controlled writeback only while the `change` callback is running; the same
/// write from anywhere else is an external replacement and withdraws a grant.
/// Emptying the value always withdraws it. A replacement can never grant it.
fn eligibility_after_password_change(
    eligible: bool,
    before: &str,
    after: &str,
    controlled_writeback: bool,
) -> bool {
    if after.is_empty() {
        false
    } else if after == before {
        eligible
    } else {
        eligible && controlled_writeback
    }
}

/// The reveal grant is deliberately paired with the call stack that owns an
/// edit: the caller's `change` handler may write the accepted result (even a
/// normalized one) to `password`, but a timer, another handler or a parent
/// update cannot silently inherit a grant for a different replacement value.
#[derive(Clone)]
struct RevealEligibility {
    eligible: Signal<bool>,
    last_password: Stored<String>,
    writeback_active: Rc<Cell<bool>>,
}

impl RevealEligibility {
    fn new(password: Signal<String>, eligible: Signal<bool>) -> Self {
        let state = Self {
            eligible,
            last_password: stored(password.get_untracked()),
            writeback_active: Rc::new(Cell::new(false)),
        };
        let watched = state.clone();
        effect(move || {
            let current = password.get();
            let previous = watched.last_password.replace(current.clone());
            if current == previous {
                return;
            }
            watched.eligible.set(eligibility_after_password_change(
                watched.eligible.get_untracked(),
                &previous,
                &current,
                watched.writeback_active.get(),
            ));
        });
        state
    }

    /// Marks exactly the synchronous execution of the caller's `change`
    /// handler as a controlled writeback. The guard restores the flag on
    /// unwind as well, so a panic cannot leave later external writes trusted.
    fn run_writeback<R>(&self, change: impl FnOnce() -> R) -> R {
        let _window = WritebackWindow {
            active: self.writeback_active.clone(),
            previous: self.writeback_active.replace(true),
        };
        change()
    }
}

struct WritebackWindow {
    active: Rc<Cell<bool>>,
    previous: bool,
}

impl Drop for WritebackWindow {
    fn drop(&mut self) {
        self.active.set(self.previous);
    }
}

/// Only Peek uses the secondary plaintext input. Hidden stays masked and
/// Visible keeps NSH's ordinary (intentionally accessible) plain editor.
fn reveal_shows_plaintext(
    mode: PasswordRevealMode,
    can_reveal: bool,
    pressed: bool,
    a11y_revealed: bool,
    key_revealed: bool,
) -> bool {
    mode == PasswordRevealMode::Peek && can_reveal && (pressed || a11y_revealed || key_revealed)
}

/// The template's 30 DIP, non-tab-stop reveal button. Its underlay and glyph
/// change immediately with pointer state (the PasswordBox template has no
/// visual transitions). The hit target itself takes no keyboard focus, so
/// holding it does not move the caret or its selection out of the editor.
fn reveal_button(
    p: Palette,
    pressed: Signal<bool>,
    a11y_revealed: Signal<bool>,
    key_revealed: Signal<bool>,
) -> View {
    let active = move || pressed.get() || a11y_revealed.get() || key_revealed.get();
    let label = move || {
        if active() {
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
                        if active() {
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
                .text_color(move || if active() { p.ink_tertiary } else { p.muted }),
        )
}

#[cfg(target_os = "windows")]
fn shortcut_keys_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

    const ALT: i32 = 0x12;
    const F8: i32 = 0x77;
    // SAFETY: GetAsyncKeyState is a read-only query of the current keyboard
    // state and accepts every virtual-key code.
    unsafe {
        (GetAsyncKeyState(ALT) as u16 & 0x8000 != 0) && (GetAsyncKeyState(F8) as u16 & 0x8000 != 0)
    }
}

#[cfg(not(target_os = "windows"))]
fn shortcut_keys_held() -> bool {
    // Alt+F8 is WinUI's Windows keyboard reveal gesture. NSH's other desktop
    // backends do not expose its physical modifier state.
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::element::Runtime;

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
            true,
            true,
        ));
        for (focused, space, disabled, non_empty, eligible) in [
            (false, true, false, true, true),
            (true, false, false, true, true),
            (true, true, true, true, true),
            (true, true, false, false, true),
            (true, true, false, true, false),
        ] {
            assert!(!reveal_available(
                PasswordRevealMode::Peek,
                focused,
                space,
                disabled,
                non_empty,
                eligible,
            ));
        }
        for mode in [PasswordRevealMode::Hidden, PasswordRevealMode::Visible] {
            assert!(!reveal_available(mode, true, true, false, true, true));
        }
    }

    #[test]
    fn reveal_eligibility_requires_a_user_edit_from_empty() {
        // An existing password cannot be revealed just by focusing it.
        assert!(!eligibility_after_edit(false, false, "seeded"));
        assert!(!eligibility_after_edit(false, false, "seeded and edited"));
        // Deleting to empty withdraws eligibility, even if it was granted.
        assert!(!eligibility_after_edit(true, false, ""));
        // Only entering text into an empty field grants it.
        assert!(eligibility_after_edit(false, true, "a"));
        assert!(eligibility_after_edit(true, true, "b"));
        // Further user edits keep an existing grant.
        assert!(eligibility_after_edit(true, false, "ab"));
    }

    #[test]
    fn only_a_controlled_nonempty_change_preserves_reveal_eligibility() {
        // Accepting an edit may even normalize its text before writing it back.
        assert!(eligibility_after_password_change(true, "abc", "ABC", true));
        // The writeback only preserves; a grant needs the qualifying edit first.
        assert!(!eligibility_after_password_change(false, "", "ABC", true));
        assert!(!eligibility_after_password_change(
            false,
            "abc",
            "replacement",
            true
        ));
        // Writes outside the change callback are replacements, never new grants.
        assert!(!eligibility_after_password_change(
            true,
            "abc",
            "replacement",
            false
        ));
        assert!(!eligibility_after_password_change(false, "", "seed", false));
        // Clearing revokes a grant even when the caller clears from change.
        assert!(!eligibility_after_password_change(true, "abc", "", true));
        assert!(!eligibility_after_password_change(false, "", "", true));
        // An unchanged effective value never withdraws an existing grant.
        assert!(eligibility_after_password_change(true, "abc", "abc", false));
        assert!(!eligibility_after_password_change(
            false, "abc", "abc", true
        ));
    }

    #[test]
    fn controlled_writeback_keeps_the_grant_but_external_replacement_revokes_it() {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let password = signal(String::new());
        let eligible = signal(false);
        let state = RevealEligibility::new(password, eligible);
        let edit = |was_empty, next: &str| {
            eligible.set(eligibility_after_edit(eligible.get(), was_empty, next));
        };

        // Programmatic seeds never grant eligibility.
        password.set("seeded".into());
        assert!(!eligible.get());
        edit(false, "seeded and edited");
        state.run_writeback(|| password.set("SEEDED AND EDITED".into()));
        assert!(!eligible.get());

        // Typing into an empty field grants it. A synchronous controlled
        // writeback keeps it even when the caller transforms the proposal.
        password.set(String::new());
        edit(true, "abc");
        state.run_writeback(|| password.set("ABC".into()));
        assert!(eligible.get());
        assert_eq!(password.get_untracked(), "ABC");
        edit(false, "ABCd");
        state.run_writeback(|| password.set("ABCd".into()));
        assert!(eligible.get());

        // Replacing an eligible password from outside that callback withdraws
        // the grant immediately. The reveal button and any active peek depend
        // on this grant, so the replacement cannot be shown by the old reveal.
        password.set("replacement".into());
        assert!(!eligible.get());
        assert!(!reveal_available(
            PasswordRevealMode::Peek,
            true,
            true,
            false,
            !password.get_untracked().is_empty(),
            eligible.get(),
        ));
        assert!(!reveal_shows_plaintext(
            PasswordRevealMode::Peek,
            false,
            true,
            true,
            true,
        ));

        // The user must clear and enter a new value before revealing again.
        edit(false, "");
        assert!(!eligible.get());
        password.set("fresh".into());
        assert!(!eligible.get());
        edit(true, "fresh");
        state.run_writeback(|| password.set("fresh".into()));
        assert!(eligible.get());
        assert!(reveal_available(
            PasswordRevealMode::Peek,
            true,
            true,
            false,
            !password.get_untracked().is_empty(),
            eligible.get(),
        ));
    }

    #[test]
    fn peek_preview_uses_the_plaintext_overlay_but_keeps_the_primary_editor_masked() {
        assert!(matches!(
            PasswordRevealMode::Peek,
            PasswordRevealMode::Hidden | PasswordRevealMode::Peek
        ));
        assert!(!matches!(
            PasswordRevealMode::Visible,
            PasswordRevealMode::Hidden | PasswordRevealMode::Peek
        ));
        for mode in [PasswordRevealMode::Hidden, PasswordRevealMode::Visible] {
            assert!(!reveal_shows_plaintext(mode, true, true, true, true));
        }
        assert!(!reveal_shows_plaintext(
            PasswordRevealMode::Peek,
            false,
            true,
            true,
            true
        ));
        assert!(!reveal_shows_plaintext(
            PasswordRevealMode::Peek,
            true,
            false,
            false,
            false
        ));
        for (pressed, a11y, key) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
            (true, true, true),
        ] {
            assert!(reveal_shows_plaintext(
                PasswordRevealMode::Peek,
                true,
                pressed,
                a11y,
                key,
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
