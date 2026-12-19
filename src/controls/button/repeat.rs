//! Hold ownership, timing and cancellation for RepeatButton.

use std::{rc::Rc, time::Duration};

use nsh_core::{
    KeyCapture, KeyEvent, PressEvent, TouchEvent, TouchPhase, element::desktop::current_window,
    prelude::*, time,
};

use super::super::interaction::button_activation_keys;
use super::{ButtonAppearance, button_chrome, button_padding, button_text};
use crate::theme::FluentTheme;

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
    repeat_button(
        label.into(),
        disabled.into(),
        delay_ms,
        interval_ms,
        Rc::new(press),
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ActivationKey {
    Space,
    Enter,
    NumpadEnter,
}

impl ActivationKey {
    fn from_event(event: &KeyEvent) -> Option<Self> {
        match event.code.as_str() {
            "Space" => Some(Self::Space),
            "Enter" => Some(Self::Enter),
            "NumpadEnter" => Some(Self::NumpadEnter),
            _ => match event.key.as_str() {
                " " => Some(Self::Space),
                "Enter" => Some(Self::Enter),
                _ => None,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Hold {
    Pointer(u32),
    Keyboard(ActivationKey),
}

#[derive(Clone, Copy)]
struct Repeat {
    hold: Signal<Option<Hold>>,
    timer: Stored<Option<Spawned<()>>>,
    disabled: Prop<bool>,
    first_wait: Duration,
    interval: Duration,
    owner: Owner,
}

impl Repeat {
    fn new(disabled: Prop<bool>, delay_ms: u64, interval_ms: u64) -> Self {
        let interval = Duration::from_millis(interval_ms.max(1));
        let repeat = Self {
            hold: signal(None),
            timer: stored(None),
            disabled,
            first_wait: if delay_ms == 0 {
                interval
            } else {
                Duration::from_millis(delay_ms)
            },
            interval,
            owner: Owner::current(),
        };
        effect(move || {
            if disabled.get() {
                repeat.stop();
            }
        });
        current_window().on_focus_change(move |focused| {
            if !focused {
                repeat.stop();
            }
        });
        repeat
    }

    fn start(self, hold: Hold, press: &Rc<dyn Fn()>) {
        if self.disabled.get_untracked() || self.hold.get_untracked().is_some() {
            return;
        }
        self.hold.set(Some(hold));
        let mut next = time::now() + self.first_wait;
        press();
        // The callback may itself disable the control. Check before arming
        // the task as well as at each tick, without waiting for the effect.
        if !self.can_continue(hold) {
            return;
        }
        let press = Rc::clone(press);
        let task = self.owner.run(|| {
            spawn(async move {
                loop {
                    timer_until(next).await;
                    if !self.can_continue(hold) {
                        break;
                    }
                    press();
                    if !self.can_continue(hold) {
                        break;
                    }
                    // Keep the cadence, but don't deliver missed ticks in a burst.
                    let scheduled = next + self.interval;
                    let now = time::now();
                    next = if scheduled <= now {
                        now + self.interval
                    } else {
                        scheduled
                    };
                }
            })
        });
        self.timer.replace(Some(task));
    }

    fn can_continue(self, hold: Hold) -> bool {
        if self.hold.get_untracked() != Some(hold) {
            return false;
        }
        if self.disabled.get_untracked() {
            self.stop();
            return false;
        }
        true
    }

    fn release(self, hold: Hold) {
        if self.hold.get_untracked() == Some(hold) {
            self.stop();
        }
    }

    fn blur(self) {
        if matches!(self.hold.get_untracked(), Some(Hold::Keyboard(_))) {
            self.stop();
        }
    }

    fn stop(self) {
        if self.hold.get_untracked().is_some() {
            self.hold.set(None);
        }
        if let Some(task) = self.timer.replace(None) {
            task.cancel();
        }
    }
}

fn repeat_button(
    label: Prop<SharedString>,
    disabled: Prop<bool>,
    delay_ms: u64,
    interval_ms: u64,
    press: Rc<dyn Fn()>,
) -> impl IntoElement {
    let repeat = Repeat::new(disabled, delay_ms, interval_ms);
    let size = stored(None);
    let on_pointer = Rc::clone(&press);
    let on_key = Rc::clone(&press);
    let held = Prop::bind(move || repeat.hold.get().is_some() && !disabled.get());

    // The native view owns the Tab stop, focus ring and accessibility role.
    // It reports desktop mouse and pen as touches, with a stable pointer ID
    // and end/cancel events to the original target, even across its edge.
    let surface = view()
        .role(AccessibilityRole::Button)
        .optional_label(Prop::bind(move || Some(label.get())))
        .disabled(disabled)
        .on_layout(move |bounds: &Bounds<Points>| {
            size.replace(Some(bounds.size));
        })
        .on_touch(move |event: &TouchEvent| {
            for p in event.points.iter().filter(|p| p.changed) {
                let hold = Hold::Pointer(p.id);
                match event.phase {
                    TouchPhase::Start => repeat.start(hold, &on_pointer),
                    TouchPhase::Move => {
                        // Both children take no pointer input: the original
                        // target is this view, so location is already local.
                        if size.with(|size| {
                            size.is_some_and(|s| {
                                p.location.x < px(0.0)
                                    || p.location.y < px(0.0)
                                    || p.location.x >= s.width
                                    || p.location.y >= s.height
                            })
                        }) {
                            repeat.release(hold);
                        }
                    }
                    TouchPhase::End | TouchPhase::Cancel => repeat.release(hold),
                }
            }
        })
        .capture_keys(KeyCapture::keys(button_activation_keys()))
        .on_key_down(move |event: &KeyEvent| {
            if event.default_prevented
                && !event.repeat
                && !event.modifiers.ctrl
                && !event.modifiers.alt
                && !event.modifiers.cmd
                && !event.modifiers.alt_graph
                && let Some(key) = ActivationKey::from_event(event)
            {
                repeat.start(Hold::Keyboard(key), &on_key);
            }
        })
        .on_key_up(move |event: &KeyEvent| {
            if let Some(key) = ActivationKey::from_event(event) {
                repeat.release(Hold::Keyboard(key));
            }
        })
        .on_blur(move || repeat.blur())
        .on_press(move |event: &PressEvent| {
            // UIA Invoke / AXPress are native presses without pointer clicks.
            // Captured activation keys never reach this native default.
            if event.clicks == 0 && !disabled.get_untracked() {
                press();
            }
        });

    button_padding(button_chrome(
        surface,
        FluentTheme::current(),
        ButtonAppearance::Default,
        disabled,
        Some(held),
    ))
    .child(button_text(label).pointer_events(PointerEvents::None))
}
