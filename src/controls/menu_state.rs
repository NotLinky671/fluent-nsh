//! Open requests shared by menu buttons. Trigger input and popup placement stay separate.

use std::rc::Rc;

use nsh_core::{element::Memo, prelude::*};

pub(super) fn menu_state(
    open: Prop<Option<bool>>,
    default_open: bool,
    disabled: Prop<bool>,
    on_open_change: Rc<dyn Fn(bool)>,
) -> (Memo<bool>, impl Fn(bool) + Copy) {
    let local = signal(default_open);
    let visible = computed(move || open.get().unwrap_or_else(|| local.get()));
    let notify = stored(on_open_change);
    let change = move |next| {
        let Some(current) = untracked(|| visible.try_get()) else {
            return;
        };
        if next == current || (next && disabled.get_untracked()) {
            return;
        }
        notify.get()(next);
        // The callback can unmount us or switch control modes synchronously.
        // Only write a still-local request; never mirror a controlled value.
        if untracked(|| local.try_get()).is_some() && open.get_untracked().is_none() {
            local.try_set(next);
        }
    };
    (visible, change)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::element::{Runtime, create_root};

    #[test]
    fn disabled_blocks_opening_but_not_closing_and_duplicates_are_silent() {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let disabled = signal(true);
        let requests = stored(Vec::new());
        let (visible, change) = menu_state(
            None.into(),
            true,
            disabled.into(),
            Rc::new(move |next| {
                requests.with(|log| log.push(next));
            }),
        );
        assert!(visible.get());
        change(true);
        change(false);
        change(false);
        change(true);
        assert!(!visible.get());
        assert_eq!(requests.get(), [false]);
        disabled.set(false);
        change(true);
        change(true);
        assert!(visible.get());
        assert_eq!(requests.get(), [false, true]);
    }

    #[test]
    fn rejected_requests_can_retry_and_acceptance_does_not_overwrite_local_state() {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let external = signal(Some(false));
        let requests = stored(Vec::new());
        let (visible, change) = menu_state(
            external.into(),
            false,
            false.into(),
            Rc::new(move |next| {
                requests.with(|log| log.push(next));
                if requests.get().len() == 2 {
                    external.set(Some(next));
                }
            }),
        );
        change(true);
        assert!(!visible.get());
        change(true);
        assert!(visible.get());
        change(true);
        change(false);
        change(false);
        assert!(visible.get());
        assert_eq!(requests.get(), [true, true, false, false]);
        external.set(None);
        assert!(!visible.get());
    }

    #[test]
    fn callback_can_take_control_or_release_it_for_the_current_request() {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let external = signal(None);
        let (visible, change) = menu_state(
            external.into(),
            false,
            false.into(),
            Rc::new(move |next| {
                assert!(next);
                external.set(if external.get_untracked().is_none() {
                    Some(false)
                } else {
                    None
                });
            }),
        );
        change(true); // Take control and refuse. The local value stays false.
        assert!(!visible.get());
        external.set(None);
        assert!(!visible.get());
        external.set(Some(false));
        change(true); // Release control. This same request must now write locally.
        assert!(visible.get());
        external.set(Some(false));
        assert!(!visible.get());
        external.set(None);
        assert!(visible.get()); // Resume the last local value, not default_open.
    }

    #[test]
    fn local_write_happens_after_notification() {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let current = stored(None::<Memo<bool>>);
        let (visible, change) = menu_state(
            None.into(),
            false,
            false.into(),
            Rc::new(move |next| assert_ne!(next, current.get().unwrap().get_untracked())),
        );
        current.replace(Some(visible));
        change(true);
        assert!(visible.get());
        change(false);
        assert!(!visible.get());
    }

    #[test]
    fn callback_can_unmount_the_menu_before_writeback() {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        let (owner, (visible, change)) = create_root(|| {
            let menu = Owner::current();
            menu_state(
                None.into(),
                false,
                false.into(),
                Rc::new(move |_| menu.dispose()),
            )
        });
        change(true);
        assert!(!owner.is_live());
        assert_eq!(visible.try_get(), None);
        change(true); // A late dismissal or activation must not touch disposed props.
    }
}
