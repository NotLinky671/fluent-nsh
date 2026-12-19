//! Shared focus styling and key recognition. Each control owns its listeners
//! and decides when a press is committed or cancelled.

use nsh_core::{
    KeyEvent,
    element::StyleRefinement,
    keymap::{Key, Keystroke, Modifiers},
    prelude::*,
};

use crate::theme::Palette;

pub(super) fn focus(style: StyleRefinement, palette: Palette) -> StyleRefinement {
    style
        .outline(px(2.0))
        .outline_offset(px(2.0))
        .outline_color(if palette.high_contrast {
            palette.focus
        } else {
            palette.ink
        })
}

pub(super) fn activation_key(event: &KeyEvent) -> Option<Key> {
    match event.key.as_str() {
        "Enter" => Some(Key::Enter),
        " " => Some(Key::Char(' ')),
        _ => None,
    }
}

pub(super) fn button_activation_keys() -> impl Iterator<Item = Keystroke> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::FluentTheme;
    use nsh_core::platform::Os;

    #[test]
    fn focus_ring_changes_colour_but_not_geometry_in_high_contrast() {
        let standard = Palette::STANDARD;
        let contrast = FluentTheme::system().with_high_contrast_preview().palette();
        for (palette, colour) in [(standard, standard.ink), (contrast, contrast.focus)] {
            let base = StyleRefinement::default().rounded(px(4.0));
            assert_eq!(
                focus(base.clone(), palette),
                base.outline(px(2.0))
                    .outline_offset(px(2.0))
                    .outline_color(colour)
            );
        }
    }

    #[test]
    fn captures_only_enter_and_space_with_or_without_shift() {
        let expected = ["enter", "shift+enter", "space", "shift+space"]
            .map(|s| Keystroke::parse(s, Os::Windows).unwrap());
        assert!(button_activation_keys().eq(expected));
    }
}
