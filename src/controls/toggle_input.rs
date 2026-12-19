//! ToggleButton and ToggleSwitch commit a pending activation on matching key-up.

use nsh_core::{
    KeyEvent,
    element::{KeyOptions, on_key_with},
    keymap::Key,
    prelude::*,
};

use super::interaction::activation_key;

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

pub(super) fn toggle_keyboard(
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
