use super::*;
use crate::globalization::Calendar as Locale;
use nsh_core::{
    AccessibilityState, ApproxTextEngine, Core, EventKind, EventPayload, MountItem, PayloadValue,
    Points, ROOT_ID, Size,
    animation::{Driver, sample_driver},
    element::{JsEvent, Root},
};
use std::collections::HashMap;

fn ymd(year: i32, month: u32, day: u32) -> CalendarDate {
    CalendarDate::from_ymd_opt(year, month, day).unwrap()
}
fn short(d: CalendarDate) -> String {
    Locale::new(CalendarLanguage::English, CalendarIdentifier::Gregorian).format(d, None)
}

/// The committed tree state accumulated across incremental batches.
#[derive(Default)]
struct Tree {
    labels: HashMap<u32, Option<String>>,
    state: HashMap<u32, AccessibilityState>,
    value: HashMap<u32, Option<String>>,
    texts: HashMap<u32, String>,
}
impl Tree {
    fn apply(&mut self, items: &[MountItem]) {
        for item in items {
            match item {
                MountItem::ViewProps { id, props } => {
                    self.labels
                        .insert(*id, props.accessibility.label.as_deref().map(str::to_owned));
                    self.state.insert(*id, props.accessibility.state);
                    self.value.insert(
                        *id,
                        props
                            .accessibility
                            .value
                            .as_ref()
                            .and_then(|v| v.text.as_deref())
                            .map(str::to_owned),
                    );
                }
                MountItem::AccessibilityLabel { id, label } => {
                    self.labels.insert(*id, label.as_deref().map(str::to_owned));
                }
                MountItem::Text { id, text, .. } => {
                    self.texts.insert(*id, text.text.clone());
                }
                MountItem::Delete { id } => {
                    self.labels.remove(id);
                    self.state.remove(id);
                    self.value.remove(id);
                    self.texts.remove(id);
                }
                _ => {}
            }
        }
    }
    fn trigger(&self) -> Option<u32> {
        self.state
            .iter()
            .find_map(|(id, state)| state.has_popup.then_some(*id))
    }
    fn by_label(&self, label: &str) -> Option<u32> {
        self.labels
            .iter()
            .find_map(|(id, current)| (current.as_deref() == Some(label)).then_some(*id))
    }
    fn has_text(&self, text: &str) -> bool {
        self.texts.values().any(|t| t == text)
    }
    fn value_text(&self, id: u32) -> Option<String> {
        self.value.get(&id).cloned().flatten()
    }
    fn expanded(&self, id: u32) -> Option<Option<bool>> {
        self.state.get(&id).map(|s| s.expanded)
    }
    fn disabled(&self, id: u32) -> Option<bool> {
        self.state.get(&id).map(|s| s.disabled)
    }
}
fn commit(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) {
    if let Some(batch) = core.commit() {
        tree.apply(&batch.items);
    }
}
/// The engine hands the core's queued events back to it as component events.
fn pump(core: &mut Core<ApproxTextEngine>) {
    loop {
        let mut events = Vec::new();
        core.take_events(&mut events);
        if events.is_empty() {
            break;
        }
        for event in events {
            if let JsEvent::Event(id, kind, payload) = event {
                core.component_event(id, kind, &payload);
            }
        }
    }
}
fn test_core() -> Core<ApproxTextEngine> {
    Core::new(
        ApproxTextEngine,
        Size {
            width: Points(420.),
            height: Points(520.),
        },
    )
}

#[component]
fn Empty() -> impl IntoElement {
    fluent_calendar_date_picker(
        None::<CalendarDate>,
        CalendarDatePickerSettings {
            header: Some(SharedString::from("Calendar")).into(),
            today: ymd(2026, 12, 26),
            ..Default::default()
        },
        |_| {},
    )
}

#[component]
fn Formatted() -> impl IntoElement {
    fluent_calendar_date_picker(
        Some(ymd(2026, 12, 26)),
        CalendarDatePickerSettings {
            today: ymd(2026, 12, 26),
            date_format: Some(SharedString::from(
                "{year.full}-{month.integer(2)}-{day.integer(2)}",
            ))
            .into(),
            ..Default::default()
        },
        |_| {},
    )
}

#[test]
fn defaults_follow_winui() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let settings = CalendarDatePickerSettings::default();
    assert_eq!(settings.placeholder.get().as_str(), "select a date");
    assert!(!settings.group_labels.get());
    assert!(settings.out_of_scope.get());
    assert!(!settings.disabled.get());
    assert_eq!(settings.language.get(), CalendarLanguage::English);
    assert_eq!(settings.identifier.get(), CalendarIdentifier::Gregorian);
    let today = ymd(2026, 12, 26);
    assert_eq!(default_min(today), ymd(1926, 1, 1));
    assert_eq!(default_max(today), ymd(2126, 12, 31));
    assert_eq!(default_min(ymd(50, 6, 1)), ymd(1, 1, 1));
    assert_eq!(default_max(ymd(9999, 6, 1)), ymd(9999, 12, 31));
}

#[test]
fn shows_placeholder_header_and_formatted_dates() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Empty>(|| ()));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("select a date"));
    assert!(tree.has_text("Calendar"));
    let id = tree.trigger().expect("trigger");
    assert_eq!(tree.labels.get(&id).unwrap().as_deref(), Some("Calendar"));
    assert_eq!(tree.value_text(id).as_deref(), Some("select a date"));
    assert_eq!(tree.expanded(id), Some(Some(false)));
    assert!(tree.state[&id].has_popup);

    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Formatted>(|| ()));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("2026-12-26"));
    let id = tree.trigger().unwrap();
    assert_eq!(tree.value_text(id).as_deref(), Some("2026-12-26"));
}

#[component]
fn Interactive() -> impl IntoElement {
    let date = signal(Some(ymd(2026, 12, 10)));
    let calls = signal(0);
    let settings = CalendarDatePickerSettings {
        today: ymd(2026, 12, 26),
        min_date: Some(ymd(2026, 12, 1)).into(),
        max_date: Some(ymd(2026, 12, 31)).into(),
        ..Default::default()
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_calendar_date_picker(date, settings, move |d| {
            calls.update(|n| *n += 1);
            date.set(d);
        }))
}

#[test]
fn opens_selects_clears_and_closes() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().expect("trigger");
    assert!(tree.has_text(&short(ymd(2026, 12, 10))));
    assert_eq!(tree.value_text(trigger_id), Some(short(ymd(2026, 12, 10))));

    // Pressing the field opens the CalendarView flyout.
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("December 2026"));
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    let day = tree.by_label("2026-12-15").expect("day cell");
    assert!(core.component_event(day, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    assert!(tree.has_text(&short(ymd(2026, 12, 15))));
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));

    // Reopen and pick the chosen day: the date clears and the flyout stays open.
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    let chosen = tree.by_label("2026-12-15").expect("chosen day");
    assert!(core.component_event(chosen, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=2"));
    assert!(tree.has_text("select a date"));
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));

    // Choosing another day closes again.
    let other = tree.by_label("2026-12-20").expect("other day");
    assert!(core.component_event(other, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=3"));
    assert!(tree.has_text(&short(ymd(2026, 12, 20))));
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
}

#[component]
fn Ranged() -> impl IntoElement {
    let date = signal(Some(ymd(2026, 11, 15)));
    let calls = signal(0);
    let settings = CalendarDatePickerSettings {
        today: ymd(2026, 12, 26),
        min_date: Some(ymd(2026, 12, 10)).into(),
        max_date: Some(ymd(2026, 12, 20)).into(),
        ..Default::default()
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_calendar_date_picker(date, settings, move |d| {
            calls.update(|n| *n += 1);
            date.set(d);
        }))
}

#[test]
fn coerces_dates_into_range_and_disables_out_of_range_days() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Ranged>(|| ()));
    commit(&mut core, &mut tree);
    // The out-of-range date is reported back clamped to MinDate.
    assert!(tree.has_text("calls=1"));
    assert!(tree.has_text(&short(ymd(2026, 12, 10))));
    let trigger_id = tree.trigger().unwrap();
    assert_eq!(tree.value_text(trigger_id), Some(short(ymd(2026, 12, 10))));
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let before = tree.by_label("2026-12-09").expect("day before min");
    let at_min = tree.by_label("2026-12-10").expect("min day");
    let after = tree.by_label("2026-12-21").expect("day after max");
    assert_eq!(tree.disabled(before), Some(true));
    assert_eq!(tree.disabled(at_min), Some(false));
    assert_eq!(tree.disabled(after), Some(true));
    // An out-of-range day changes nothing.
    core.component_event(before, EventKind::Press, &EventPayload::None);
    commit(&mut core, &mut tree);
    assert!(!tree.has_text("calls=2"));
    assert!(tree.has_text(&short(ymd(2026, 12, 10))));
}

#[component]
fn SwappedRange() -> impl IntoElement {
    let date = signal(Some(ymd(2026, 11, 15)));
    let calls = signal(0);
    let settings = CalendarDatePickerSettings {
        today: ymd(2026, 12, 26),
        min_date: Some(ymd(2026, 12, 20)).into(),
        max_date: Some(ymd(2026, 12, 10)).into(),
        ..Default::default()
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_calendar_date_picker(date, settings, move |d| {
            calls.update(|n| *n += 1);
            date.set(d);
        }))
}

#[test]
fn swapped_min_and_max_exchange_bounds() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<SwappedRange>(|| ()));
    commit(&mut core, &mut tree);
    // MaxDate precedes MinDate, so the bounds swap to 10..20 December.
    assert!(tree.has_text("calls=1"));
    assert!(tree.has_text(&short(ymd(2026, 12, 10))));
    let trigger_id = tree.trigger().unwrap();
    assert_eq!(tree.value_text(trigger_id), Some(short(ymd(2026, 12, 10))));
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(
        tree.disabled(tree.by_label("2026-12-09").expect("before min")),
        Some(true)
    );
    assert_eq!(
        tree.disabled(tree.by_label("2026-12-10").expect("min day")),
        Some(false)
    );
    assert_eq!(
        tree.disabled(tree.by_label("2026-12-20").expect("max day")),
        Some(false)
    );
    assert_eq!(
        tree.disabled(tree.by_label("2026-12-21").expect("after max")),
        Some(true)
    );
}

#[component]
fn DisabledPicker() -> impl IntoElement {
    let date = signal(Some(ymd(2026, 12, 10)));
    let calls = signal(0);
    fluent_calendar_date_picker(
        date,
        CalendarDatePickerSettings {
            today: ymd(2026, 12, 26),
            disabled: true.into(),
            ..Default::default()
        },
        move |d| {
            calls.update(|n| *n += 1);
            date.set(d);
        },
    )
}

#[test]
fn disabled_field_does_not_open() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<DisabledPicker>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().unwrap();
    assert_eq!(tree.disabled(trigger_id), Some(true));
    core.component_event(trigger_id, EventKind::Press, &EventPayload::None);
    commit(&mut core, &mut tree);
    assert!(!tree.has_text("December 2026"));
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
}

#[test]
fn escape_closes_the_flyout() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().unwrap();
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    assert!(core.component_event(
        ROOT_ID,
        EventKind::KeyCommand,
        &EventPayload::Value(PayloadValue::Number(
            nsh_core::keymap::OVERLAY_ESCAPE as f64
        ))
    ));
    pump(&mut core);
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
}

#[test]
fn motion_follows_popup_theme_transition() {
    assert_eq!(translate_from(Placement::Bottom), -50.0);
    assert_eq!(translate_from(Placement::Top), 50.0);
    assert_eq!(translate_from(Placement::Left), -50.0);
    assert_eq!(SHOW_TRANSLATE_MS, 367.0);
    assert_eq!(SHOW_OPACITY_MS, 83.0);
    assert_eq!(SHOW_OPACITY_DELAY_MS, 83);
    assert_eq!(HIDE_OPACITY_MS, 83.0);
    let translate = sample_driver(
        Driver::Timing {
            to: 0.0,
            duration_ms: SHOW_TRANSLATE_MS,
            easing: SHOW_CURVE,
            delay_ms: 0.0,
            frame_rate: None,
        },
        -TRANSLATE_DISTANCE,
        0.01,
        60,
    );
    assert_eq!(translate[0], -50.0);
    assert_eq!(*translate.last().unwrap(), 0.0);
    assert!(translate.windows(2).all(|w| w[1] >= w[0]));
    // The curve starts fast: at 100 ms it is already past halfway.
    assert!(translate[10] > -25.0, "100 ms: {}", translate[10]);
    // Opacity holds at zero for the first 83 ms, then reaches one 83 ms later.
    let fade = sample_driver(
        Driver::Timing {
            to: 1.0,
            duration_ms: SHOW_OPACITY_MS,
            easing: Easing::Linear,
            delay_ms: SHOW_OPACITY_DELAY_MS as f32,
            frame_rate: None,
        },
        0.0,
        0.01,
        40,
    );
    assert_eq!(fade[0], 0.0);
    assert_eq!(fade[8], 0.0);
    assert!(fade[9] > 0.0 && fade[9] < 0.2, "90 ms: {}", fade[9]);
    assert!((fade[16] - 0.9).abs() < 0.2, "160 ms: {}", fade[16]);
    assert_eq!(*fade.last().unwrap(), 1.0);
    let hide = sample_driver(
        Driver::Timing {
            to: 0.0,
            duration_ms: HIDE_OPACITY_MS,
            easing: Easing::Linear,
            delay_ms: 0.0,
            frame_rate: None,
        },
        1.0,
        0.01,
        20,
    );
    assert_eq!(hide[0], 1.0);
    assert_eq!(*hide.last().unwrap(), 0.0);
    assert!(hide.len() <= 10, "hide lasts 83 ms: {} samples", hide.len());
}
