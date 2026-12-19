//! WinUI navigation policy for the two stock RadioButtons layouts. Use
//! NSH's press and accessibility primitives on the single focusable host.

use std::rc::Rc;

use nsh_core::{
    AccessibilityState, Checked,
    element::{ElementRef, KeyOptions, layout_rtl, on_key_with},
    keymap::When,
    prelude::*,
};

use super::{self as radio, RadioOption, radio_label, radio_style};
use crate::controls::interaction::focus;

struct Member {
    node: ElementRef,
    checked: Prop<bool>,
    disabled: Prop<bool>,
    select: Rc<dyn Fn()>,
}

#[derive(Clone, Copy)]
enum Direction {
    Previous,
    Next,
}

fn next_enabled(
    from: usize,
    len: usize,
    direction: Direction,
    mut enabled: impl FnMut(usize) -> bool,
) -> Option<usize> {
    match direction {
        Direction::Previous => (0..from).rev().find(|&index| enabled(index)),
        Direction::Next => (from + 1..len).find(|&index| enabled(index)),
    }
}

pub(super) fn options(
    header: &'static str,
    row: bool,
    options: impl IntoIterator<Item = RadioOption>,
) -> View {
    let focused = signal(None::<usize>);
    let (elements, members): (Vec<_>, Vec<_>) = options
        .into_iter()
        .map(|option| {
            (
                (option.label, option.theme),
                Member {
                    node: element_ref(),
                    checked: option.checked,
                    disabled: option.disabled,
                    select: option.select,
                },
            )
        })
        .unzip();
    let members: Rc<[Member]> = members.into();
    let stop = {
        let members = members.clone();
        computed(move || {
            if let Some(index) = focused.get()
                && !members[index].disabled.get()
            {
                return Some(index);
            }
            let mut enabled = members
                .iter()
                .enumerate()
                .filter(|(_, m)| !m.disabled.get());
            let (first, item) = enabled.next()?;
            Some(if item.checked.get() {
                first
            } else {
                enabled
                    .find(|(_, m)| m.checked.get())
                    .map_or(first, |(i, _)| i)
            })
        })
    };
    bind_arrows(row, focused, members.clone());

    view()
        .role(AccessibilityRole::Radiogroup)
        .when(!header.is_empty(), |group| group.label(header))
        .items_start()
        .when(row, |group| {
            group.w_full().flex_row().gap(px(radio::COLUMN_GAP))
        })
        .when(!row, |group| group.flex_col().gap(px(radio::ROW_GAP)))
        .children(
            elements
                .into_iter()
                .enumerate()
                .map(|(index, (label, theme))| {
                    let Member {
                        node,
                        checked,
                        disabled,
                        select,
                    } = &members[index];
                    let (checked, disabled, select) = (*checked, *disabled, select.clone());
                    radio_style(view(), theme)
                        .focus_visible(move |s| focus(s, theme.palette))
                        .when(row, |element| {
                            // Uniform columns can shrink to fit a narrow sample.
                            element
                                .w(px(radio::MIN_WIDTH))
                                .min_w(px(radio::MARK_SIZE + radio::LABEL_GAP))
                                .flex_shrink(1.0)
                        })
                        .element_ref(node)
                        .disabled(disabled)
                        .role(AccessibilityRole::Radio)
                        .label(label)
                        .accessibility_state(move || {
                            let on = checked.get();
                            AccessibilityState {
                                checked: Some(if on { Checked::True } else { Checked::False }),
                                selected: on,
                                ..Default::default()
                            }
                        })
                        .on_press(move |_: &()| {
                            if !disabled.get_untracked() && !checked.get_untracked() {
                                select();
                            }
                        })
                        .focusable(move || stop.get() == Some(index))
                        .on_focus(move || focused.set(Some(index)))
                        .on_blur(move || {
                            // An arrow may already have made another radio the stop.
                            if focused.get_untracked() == Some(index) {
                                focused.set(None);
                            }
                        })
                        .child(radio::indicator(theme.palette, theme, checked, disabled))
                        .child(radio_label(label, theme.palette, disabled))
                }),
        )
}

fn bind_arrows(row: bool, focused: Signal<Option<usize>>, members: Rc<[Member]>) {
    let active = computed(move || focused.get().is_some());
    effect(move || {
        if !active.get() {
            return;
        }
        let rtl = row && layout_rtl();
        for (key, direction) in [
            ("up", Direction::Previous),
            ("down", Direction::Next),
            (if rtl { "right" } else { "left" }, Direction::Previous),
            (if rtl { "left" } else { "right" }, Direction::Next),
        ] {
            if !row && matches!(key, "left" | "right") {
                continue;
            }
            for focus_only in [false, true] {
                let members = members.clone();
                let key = if focus_only {
                    format!("ctrl+{key}")
                } else {
                    key.to_owned()
                };
                on_key_with(
                    &key,
                    KeyOptions {
                        when: When::NotEditing,
                        repeat: true,
                        for_focus: true,
                        ..Default::default()
                    },
                    move |_| {
                        let Some(index) = focused.get_untracked() else {
                            return;
                        };
                        let Some(next) = next_enabled(index, members.len(), direction, |i| {
                            !members[i].disabled.get_untracked()
                        }) else {
                            return;
                        };
                        // Set the native Tab stop before requesting focus. The
                        // next repeat reads this index, even if the focus event
                        // for the preceding key hasn't come back yet.
                        focused.set(Some(next));
                        let target = &members[next];
                        target.node.focus();
                        if !focus_only && !target.checked.get_untracked() {
                            (target.select)();
                        }
                    },
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{Direction::*, next_enabled};

    #[test]
    fn arrows_skip_disabled_without_wrapping() {
        let enabled = |index| [false, true, false, true, false][index];
        assert_eq!(next_enabled(1, 5, Next, enabled), Some(3));
        assert_eq!(next_enabled(3, 5, Previous, enabled), Some(1));
        assert_eq!(next_enabled(3, 5, Next, enabled), None);
        assert_eq!(next_enabled(1, 5, Previous, enabled), None);
    }
}
