use super::*;
use crate::globalization::Calendar as Locale;
use nsh_core::animation::{AnimationOp, Driver};
use nsh_core::{
    AccessibilityState, ApproxTextEngine, Color, Core, EventKind, EventPayload, KeyEvent,
    MountItem, PayloadValue, Points, ROOT_ID, Size,
    element::{JsEvent, Root},
    geometry::point,
    keymap::Modifiers,
};
use std::collections::HashMap;

fn hm(hour: u32, minute: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
}

fn hms(hour: u32, minute: u32, second: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(hour, minute, second).unwrap()
}

fn english() -> Locale {
    Locale::new(CalendarLanguage::English, CalendarIdentifier::Gregorian)
}

fn chinese() -> Locale {
    Locale::new(CalendarLanguage::Chinese, CalendarIdentifier::Gregorian)
}

#[derive(Default)]
struct Tree {
    labels: HashMap<u32, Option<String>>,
    state: HashMap<u32, AccessibilityState>,
    value: HashMap<u32, Option<String>>,
    texts: HashMap<u32, String>,
    backgrounds: HashMap<u32, Color>,
    timings: Vec<(f32, f32)>,
    sets: Vec<f32>,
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
                MountItem::ViewStyle { id, style } => {
                    self.backgrounds.insert(*id, style.background_color);
                }
                MountItem::Animation(AnimationOp::Start {
                    driver:
                        Driver::Timing {
                            to, duration_ms, ..
                        },
                    ..
                }) => self.timings.push((*to, *duration_ms)),
                MountItem::Animation(AnimationOp::Set { value, .. }) => {
                    self.sets.push(*value);
                }
                MountItem::Delete { id } => {
                    self.labels.remove(id);
                    self.state.remove(id);
                    self.value.remove(id);
                    self.texts.remove(id);
                    self.backgrounds.remove(id);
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
    fn background(&self, id: u32) -> Option<Color> {
        self.backgrounds.get(&id).copied()
    }
    fn selected_labels(&self) -> Vec<String> {
        let mut labels: Vec<_> = self
            .state
            .iter()
            .filter_map(|(id, state)| {
                state
                    .selected
                    .then(|| self.labels.get(id).cloned().flatten())
                    .flatten()
            })
            .collect();
        labels.sort();
        labels
    }
}

fn commit(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) {
    if let Some(batch) = core.commit() {
        tree.apply(&batch.items);
    }
}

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

fn key(core: &mut Core<ApproxTextEngine>, id: u32, name: &str) {
    let mut event = KeyEvent::default();
    event.key = name.to_owned().into();
    event.default_prevented = true;
    assert!(core.component_event(id, EventKind::KeyDown, &EventPayload::Key(event)));
}

#[component]
fn Empty() -> impl IntoElement {
    fluent_time_picker(
        None::<NaiveTime>,
        TimePickerSettings {
            header: Some(SharedString::from("Time")).into(),
            clock: ClockIdentifier::TwelveHour.into(),
            ..Default::default()
        },
        |_| {},
    )
}

#[component]
fn EmptyInteractive() -> impl IntoElement {
    let time = signal(Option::<NaiveTime>::None);
    let calls = signal(0);
    let settings = TimePickerSettings {
        header: Some(SharedString::from("Time")).into(),
        clock: ClockIdentifier::TwelveHour.into(),
        ..Default::default()
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_time_picker(time, settings, move |next| {
            calls.update(|n| *n += 1);
            time.set(next);
        }))
}

#[component]
fn ZeroIncrement() -> impl IntoElement {
    let time = signal(Some(hm(13, 47)));
    let calls = signal(0);
    let settings = TimePickerSettings {
        header: Some(SharedString::from("Time")).into(),
        clock: ClockIdentifier::TwelveHour.into(),
        minute_increment: 0.into(),
        ..Default::default()
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_time_picker(time, settings, move |next| {
            calls.update(|n| *n += 1);
            time.set(next);
        }))
}

#[component]
fn Interactive() -> impl IntoElement {
    let time = signal(Some(hm(13, 45)));
    let calls = signal(0);
    let settings = TimePickerSettings {
        header: Some(SharedString::from("Time")).into(),
        clock: ClockIdentifier::TwelveHour.into(),
        ..Default::default()
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_time_picker(time, settings, move |next| {
            calls.update(|n| *n += 1);
            time.set(next);
        }))
}

#[component]
fn LateInteractive() -> impl IntoElement {
    let time = signal(Some(hm(23, 45)));
    let settings = TimePickerSettings {
        header: Some(SharedString::from("Time")).into(),
        clock: ClockIdentifier::TwelveHour.into(),
        ..Default::default()
    };
    view().child(fluent_time_picker(time, settings, move |next| {
        time.set(next);
    }))
}

#[component]
fn TwentyFourHour() -> impl IntoElement {
    let time = signal(Some(hm(0, 5)));
    let calls = signal(0);
    let settings = TimePickerSettings {
        header: Some(SharedString::from("Time")).into(),
        clock: ClockIdentifier::TwentyFourHour.into(),
        ..Default::default()
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_time_picker(time, settings, move |next| {
            calls.update(|n| *n += 1);
            time.set(next);
        }))
}

#[component]
fn QuarterHour() -> impl IntoElement {
    let time = signal(Some(hm(13, 47)));
    let calls = signal(0);
    let settings = TimePickerSettings {
        header: Some(SharedString::from("Time")).into(),
        clock: ClockIdentifier::TwelveHour.into(),
        minute_increment: 15.into(),
        ..Default::default()
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_time_picker(time, settings, move |next| {
            calls.update(|n| *n += 1);
            time.set(next);
        }))
}

#[component]
fn ChinesePicker() -> impl IntoElement {
    fluent_time_picker(
        None::<NaiveTime>,
        TimePickerSettings {
            clock: ClockIdentifier::TwelveHour.into(),
            language: CalendarLanguage::Chinese.into(),
            ..Default::default()
        },
        |_| {},
    )
}

#[component]
fn Disabled() -> impl IntoElement {
    fluent_time_picker(
        Some(hm(9, 0)),
        TimePickerSettings {
            clock: ClockIdentifier::TwelveHour.into(),
            disabled: true.into(),
            ..Default::default()
        },
        |_| {},
    )
}

#[test]
fn defaults_follow_winui() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let settings = TimePickerSettings::default();
    assert_eq!(settings.header.get(), None);
    assert_eq!(settings.clock.get(), ClockIdentifier::System);
    assert_eq!(settings.minute_increment.get(), 1);
    assert_eq!(settings.language.get(), CalendarLanguage::English);
    assert!(!settings.disabled.get());
}

#[test]
fn time_coercion_ignores_seconds_and_floors_minutes() {
    assert_eq!(coerce_time(hms(13, 47, 59), 1), hm(13, 47));
    assert_eq!(coerce_time(hms(13, 47, 59), 15), hm(13, 45));
    assert_eq!(coerce_time(hms(13, 59, 59), 59), hm(13, 59));
    assert_eq!(coerce_time(hms(13, 47, 30), 0), hm(13, 0));
    assert_eq!(adjusted_increment(0), 60);
    assert_eq!(adjusted_increment(15), 15);
    assert_eq!(adjusted_increment(60), 59);
}

#[test]
fn empty_field_shows_placeholders_header_and_no_value() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Empty>(|| ()));
    commit(&mut core, &mut tree);
    for placeholder in ["hour", "minute", "AM"] {
        assert!(tree.has_text(placeholder), "missing {placeholder}");
    }
    assert!(tree.has_text("Time"));
    let trigger = tree.trigger().expect("trigger");
    assert_eq!(tree.labels.get(&trigger).unwrap().as_deref(), Some("Time"));
    assert_eq!(tree.value_text(trigger).as_deref(), Some(""));
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    assert!(tree.state[&trigger].has_popup);
}

#[test]
fn opens_with_selected_preview_and_accept_commits() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    let expected = english().format_time(hm(13, 45), None, ClockIdentifier::TwelveHour);
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger), Some(Some(true)));
    assert!(tree.by_label("Accept").is_some());
    assert!(tree.by_label("Dismiss").is_some());
    for column in ["Hour", "Minute", "Period"] {
        assert!(tree.by_label(column).is_some(), "missing {column}");
    }
    assert_eq!(tree.selected_labels(), ["1", "45", "PM"]);

    let minute = tree.by_label("30").expect("minute 30");
    assert!(core.component_event(minute, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["1", "30", "PM"]);
    assert!(!tree.has_text("calls=1"));
    let accept = tree.by_label("Accept").unwrap();
    assert!(core.component_event(accept, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    let expected = english().format_time(hm(13, 30), None, ClockIdentifier::TwelveHour);
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));
}

#[test]
fn dismiss_and_escape_discard_the_preview() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let hour = tree.by_label("3").expect("hour 3");
    assert!(core.component_event(hour, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["3", "45", "PM"]);
    let dismiss = tree.by_label("Dismiss").unwrap();
    assert!(core.component_event(dismiss, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    assert!(!tree.has_text("calls=1"));
    let expected = english().format_time(hm(13, 45), None, ClockIdentifier::TwelveHour);
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));

    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let period = tree.by_label("AM").expect("AM");
    assert!(core.component_event(period, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["1", "45", "AM"]);
    assert!(core.component_event(
        ROOT_ID,
        EventKind::KeyCommand,
        &EventPayload::Value(PayloadValue::Number(
            nsh_core::keymap::OVERLAY_ESCAPE as f64
        ))
    ));
    pump(&mut core);
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    assert!(!tree.has_text("calls=1"));
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));
}

#[test]
fn keyboard_steps_columns_and_enter_accepts() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let hour = tree.by_label("Hour").unwrap();
    key(&mut core, hour, "ArrowDown");
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["2", "45", "PM"]);
    key(&mut core, hour, "ArrowRight");
    commit(&mut core, &mut tree);
    let minute = tree.by_label("Minute").unwrap();
    key(&mut core, minute, "Home");
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["00", "2", "PM"]);
    key(&mut core, minute, "End");
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["2", "59", "PM"]);
    key(&mut core, minute, "ArrowLeft");
    commit(&mut core, &mut tree);
    key(&mut core, hour, "ArrowDown");
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["3", "59", "PM"]);
    key(&mut core, hour, "ArrowRight");
    key(&mut core, minute, "ArrowRight");
    commit(&mut core, &mut tree);
    let period = tree.by_label("Period").unwrap();
    key(&mut core, period, "ArrowDown");
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["3", "59", "PM"]);
    key(&mut core, period, "ArrowUp");
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["3", "59", "AM"]);
    key(&mut core, period, "Enter");
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    let expected = english().format_time(hm(3, 59), None, ClockIdentifier::TwelveHour);
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));
}

#[test]
fn twenty_four_hour_hides_period_and_uses_two_columns() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<TwentyFourHour>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert_eq!(
        tree.value_text(trigger).as_deref(),
        Some(
            english()
                .format_time(hm(0, 5), None, ClockIdentifier::TwentyFourHour)
                .as_str()
        )
    );
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.by_label("Hour").is_some());
    assert!(tree.by_label("Minute").is_some());
    assert!(tree.by_label("Period").is_none());
    assert_eq!(tree.selected_labels(), ["0", "05"]);
    let hour = tree.by_label("9").expect("hour 9");
    assert!(core.component_event(hour, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["05", "9"]);
    let accept = tree.by_label("Accept").unwrap();
    assert!(core.component_event(accept, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    let expected = english().format_time(hm(9, 5), None, ClockIdentifier::TwentyFourHour);
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));
}

#[test]
fn minute_increment_coerces_and_limits_items() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<QuarterHour>(|| ()));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    let trigger = tree.trigger().unwrap();
    let expected = english().format_time(hm(13, 45), None, ClockIdentifier::TwelveHour);
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["1", "45", "PM"]);
    assert!(tree.by_label("00").is_some());
    assert!(tree.by_label("15").is_some());
    assert!(tree.by_label("30").is_some());
    assert!(tree.by_label("45").is_some());
    assert!(tree.by_label("01").is_none());
    let minute = tree.by_label("30").unwrap();
    assert!(core.component_event(minute, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let accept = tree.by_label("Accept").unwrap();
    assert!(core.component_event(accept, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=2"));
    let expected = english().format_time(hm(13, 30), None, ClockIdentifier::TwelveHour);
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));
}

#[test]
fn zero_increment_shows_only_zero_minutes_and_is_not_looping() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ZeroIncrement>(|| ()));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    let trigger = tree.trigger().unwrap();
    let expected = english().format_time(hm(13, 0), None, ClockIdentifier::TwelveHour);
    assert_eq!(tree.value_text(trigger).as_deref(), Some(expected.as_str()));
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["00", "1", "PM"]);
    assert!(tree.by_label("00").is_some());
    assert!(tree.by_label("01").is_none());
    assert!(tree.by_label("15").is_none());
    let minute = tree.by_label("Minute").unwrap();
    key(&mut core, minute, "ArrowDown");
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["00", "1", "PM"]);
    key(&mut core, minute, "ArrowUp");
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels(), ["00", "1", "PM"]);
}

#[test]
fn open_with_no_selection_previews_now_and_accept_commits() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<EmptyInteractive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert_eq!(tree.value_text(trigger).as_deref(), Some(""));
    assert!(tree.has_text("hour"));
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.selected_labels().len(), 3);
    let accept = tree.by_label("Accept").unwrap();
    assert!(core.component_event(accept, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    let value = tree.value_text(trigger).unwrap();
    assert!(!value.is_empty());
    assert!(!tree.has_text("hour"));
}

#[test]
fn chinese_locale_uses_chinese_placeholders_and_labels() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ChinesePicker>(|| ()));
    commit(&mut core, &mut tree);
    for placeholder in ["小时", "分钟", "上午"] {
        assert!(tree.has_text(placeholder), "missing {placeholder}");
    }
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.by_label("小时").is_some());
    assert!(tree.by_label("分钟").is_some());
    assert!(tree.by_label("时段").is_some());
    assert!(tree.by_label("上午").is_some());
    assert!(tree.by_label("下午").is_some());
}

#[test]
fn disabled_field_does_not_open() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Disabled>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert_eq!(tree.disabled(trigger), Some(true));
    core.component_event(trigger, EventKind::Press, &EventPayload::None);
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    assert!(tree.by_label("Accept").is_none());
}

#[test]
fn locale_time_order_matches_winui_patterns() {
    let en = english();
    assert_eq!(
        visual_fields(&en, ClockIdentifier::TwelveHour, true),
        vec![TimeField::Hour, TimeField::Minute, TimeField::Period]
    );
    assert_eq!(
        visual_fields(&en, ClockIdentifier::TwentyFourHour, false),
        vec![TimeField::Hour, TimeField::Minute]
    );
    for locale in [
        chinese(),
        Locale::new(
            CalendarLanguage::Tag("ar-SA"),
            CalendarIdentifier::Gregorian,
        ),
    ] {
        let twelve = visual_fields(&locale, ClockIdentifier::TwelveHour, true);
        assert_eq!(twelve.len(), 3);
        for field in [TimeField::Hour, TimeField::Minute, TimeField::Period] {
            assert!(twelve.contains(&field), "missing {field:?}");
        }
        let twenty_four = visual_fields(&locale, ClockIdentifier::TwentyFourHour, false);
        assert_eq!(twenty_four.len(), 2);
        assert!(twenty_four.contains(&TimeField::Hour));
        assert!(twenty_four.contains(&TimeField::Minute));
        assert!(!twenty_four.contains(&TimeField::Period));
    }
    let zh = visual_fields(&chinese(), ClockIdentifier::TwelveHour, true);
    assert!(zh.contains(&TimeField::Period));
}

#[test]
fn column_hover_mounts_caret_nav_buttons_until_leave() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let hour = tree.by_label("Hour").expect("hour column");
    assert!(tree.by_label("Previous").is_none());
    assert!(tree.by_label("Next").is_none());

    let mouse = |x: f32, y: f32| {
        EventPayload::Mouse(MouseEvent::new(
            point(px(x), px(y)),
            point(px(x), px(y)),
            Modifiers::default(),
            None,
        ))
    };
    assert!(core.component_event(hour, EventKind::MouseEnter, &mouse(20.0, 100.0)));
    commit(&mut core, &mut tree);
    let previous = tree.by_label("Previous").expect("Previous button");
    let next = tree.by_label("Next").expect("Next button");

    // The button base is opaque so rows behind it never show through.
    for button in [previous, next] {
        let color = tree.background(button).expect("button background");
        assert_eq!(color.to_f64().3, 1.0, "nav button background is not opaque");
        assert_ne!(color, Color::TRANSPARENT);
    }

    // Moving inside the column (including onto a nav button) keeps them.
    assert!(core.component_event(hour, EventKind::MouseMove, &mouse(20.0, 10.0)));
    commit(&mut core, &mut tree);
    assert!(tree.by_label("Previous").is_some());
    assert!(tree.by_label("Next").is_some());

    // Pressing Next steps the column and keeps the buttons mounted.
    assert!(core.component_event(next, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.selected_labels().iter().any(|name| name == "2"));
    assert!(tree.by_label("Previous").is_some());

    assert!(core.component_event(hour, EventKind::MouseLeave, &mouse(-1.0, -1.0)));
    commit(&mut core, &mut tree);
    assert!(tree.by_label("Previous").is_none());
    assert!(tree.by_label("Next").is_none());
}

#[test]
fn hour_wrap_steps_animate_in_both_directions() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<LateInteractive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let hour = tree.by_label("Hour").expect("hour column");
    // Preview starts at 11:45 PM (hour index 11 in the centre copy). Down
    // wraps 11 -> 12 in the third copy and must animate rather than jump.
    assert_eq!(tree.selected_labels(), ["11", "45", "PM"]);
    let step = |core: &mut Core<ApproxTextEngine>, tree: &mut Tree, name: &str| {
        tree.timings.clear();
        tree.sets.clear();
        key(core, hour, name);
        commit(core, tree);
    };
    step(&mut core, &mut tree, "ArrowDown");
    assert_eq!(tree.selected_labels(), ["12", "45", "PM"]);
    assert_eq!(tree.timings, vec![(-802.5, 180.0)]);
    // While the hour column scrolls, the selected row must not carry the grey
    // hover-like fill outside the fixed highlight.
    let selected_rows: Vec<u32> = tree
        .state
        .iter()
        .filter(|(_, state)| state.selected)
        .filter_map(|(id, _)| (tree.labels.get(id)?.as_deref() == Some("12")).then_some(*id))
        .collect();
    assert_eq!(selected_rows.len(), 1);
    for id in selected_rows {
        let alpha = tree.background(id).map_or(0.0, |c| c.to_f64().3);
        assert_eq!(alpha, 0.0, "selected row fill is visible during scroll");
    }

    // 12 -> 11 wraps backwards through the first copy and animates.
    step(&mut core, &mut tree, "ArrowUp");
    assert_eq!(tree.selected_labels(), ["11", "45", "PM"]);
    assert_eq!(tree.timings, vec![(-762.5, 180.0)]);

    // 11 -> 12 -> 1: the ordinary step still animates.
    step(&mut core, &mut tree, "ArrowDown");
    assert_eq!(tree.timings, vec![(-802.5, 180.0)]);
    step(&mut core, &mut tree, "ArrowDown");
    assert_eq!(tree.selected_labels(), ["1", "45", "PM"]);
    assert_eq!(tree.timings, vec![(-842.5, 180.0)]);
}
