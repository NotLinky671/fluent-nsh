use super::*;
use crate::controls::picker::{
    OFFSET_FROM_CENTER, OPEN_FINAL_SCALE, OPEN_INITIAL_SCALE, OPEN_MS, frame_at_open,
};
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

fn ymd(year: i32, month: u32, day: u32) -> CalendarDate {
    CalendarDate::from_ymd_opt(year, month, day).unwrap()
}

fn english() -> Locale {
    Locale::new(CalendarLanguage::English, CalendarIdentifier::Gregorian)
}

/// The committed tree state accumulated across incremental batches.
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
    fn selected_names(&self) -> Vec<String> {
        self.state
            .iter()
            .filter(|(_, state)| state.selected)
            .filter_map(|(id, _)| self.labels.get(id).cloned().flatten())
            .collect()
    }
    fn background(&self, id: u32) -> Option<Color> {
        self.backgrounds.get(&id).copied()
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
    fluent_date_picker(
        None::<CalendarDate>,
        DatePickerSettings {
            header: Some(SharedString::from("Date")).into(),
            today: ymd(2026, 12, 29),
            ..Default::default()
        },
        |_| {},
    )
}

#[component]
fn Interactive() -> impl IntoElement {
    let date = signal(Option::<CalendarDate>::None);
    let calls = signal(0);
    let settings = DatePickerSettings {
        header: Some(SharedString::from("Date")).into(),
        today: ymd(2026, 12, 29),
        ..DatePickerSettings::default().year_range(Some(ymd(2025, 1, 1)), Some(ymd(2027, 12, 31)))
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_date_picker(date, settings, move |d| {
            calls.update(|n| *n += 1);
            date.set(d);
        }))
}

#[component]
fn WithDate() -> impl IntoElement {
    let date = signal(Some(ymd(2026, 1, 31)));
    let calls = signal(0);
    let settings = DatePickerSettings {
        today: ymd(2026, 12, 29),
        ..DatePickerSettings::default().year_range(Some(ymd(2025, 1, 1)), Some(ymd(2027, 12, 31)))
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_date_picker(date, settings, move |d| {
            calls.update(|n| *n += 1);
            date.set(d);
        }))
}

#[test]
fn defaults_follow_winui() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let settings = DatePickerSettings::default();
    assert!(settings.day_visible.get());
    assert!(settings.month_visible.get());
    assert!(settings.year_visible.get());
    assert_eq!(settings.day_format.get().as_str(), "day");
    assert_eq!(settings.month_format.get().as_str(), "{month.full}");
    assert_eq!(settings.year_format.get().as_str(), "{year.full}");
    assert_eq!(settings.language.get(), CalendarLanguage::English);
    assert_eq!(settings.identifier.get(), CalendarIdentifier::Gregorian);
    assert!(!settings.disabled.get());
}

#[test]
fn default_year_range_is_today_plus_minus_100_years() {
    let today = ymd(2026, 12, 29);
    assert_eq!(add_years_clamped(today, -100), ymd(1926, 12, 29));
    assert_eq!(add_years_clamped(today, 100), ymd(2126, 12, 29));
    let leap = ymd(2024, 2, 29);
    assert_eq!(add_years_clamped(leap, 1), ymd(2025, 2, 28));
    assert_eq!(add_years_clamped(leap, -1), ymd(2023, 2, 28));
}

#[test]
fn empty_field_shows_placeholders_header_and_no_value() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Empty>(|| ()));
    commit(&mut core, &mut tree);
    for placeholder in ["month", "day", "year"] {
        assert!(tree.has_text(placeholder), "missing {placeholder}");
    }
    assert!(tree.has_text("Date"));
    let trigger = tree.trigger().expect("trigger");
    assert_eq!(tree.labels.get(&trigger).unwrap().as_deref(), Some("Date"));
    assert_eq!(tree.value_text(trigger).as_deref(), Some(""));
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    assert!(tree.state[&trigger].has_popup);
}

#[test]
fn opens_with_today_preview_and_accept_commits() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().expect("trigger");
    assert!(tree.has_text("month"));
    assert!(tree.has_text("day"));
    assert!(tree.has_text("year"));
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger), Some(Some(true)));
    // Preview starts at today (29 December 2026), with column labels.
    assert!(tree.has_text("December"));
    assert!(tree.has_text("29"));
    assert!(tree.has_text("2026"));
    assert!(tree.by_label("Accept").is_some());
    assert!(tree.by_label("Dismiss").is_some());
    assert!(tree.by_label("Month").is_some());
    assert!(tree.by_label("Day").is_some());
    assert!(tree.by_label("Year").is_some());

    let accept = tree.by_label("Accept").unwrap();
    assert!(core.component_event(accept, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    assert!(tree.has_text("December"));
    assert!(tree.has_text("29"));
    assert!(tree.has_text("2026"));
    let expected = english().format(ymd(2026, 12, 29), Some("day month.full year"));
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
    let day = tree.by_label("15").expect("day 15");
    assert!(core.component_event(day, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(!tree.has_text("calls=1"));
    let dismiss = tree.by_label("Dismiss").unwrap();
    assert!(core.component_event(dismiss, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    assert!(!tree.has_text("calls=1"));
    assert!(tree.has_text("month"));

    // Escape behaves like Dismiss.
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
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
}

#[test]
fn month_and_year_changes_clamp_the_day_before_accept() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<WithDate>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert!(tree.has_text("January"));
    assert!(tree.has_text("31"));
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    // Move from January to February 2026: the 31st clamps to the 28th.
    let feb = tree.by_label("February").expect("February");
    assert!(core.component_event(feb, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("February"));
    assert!(tree.has_text("28"));
    let accept = tree.by_label("Accept").unwrap();
    assert!(core.component_event(accept, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    assert!(tree.has_text("February"));
    assert!(tree.has_text("28"));

    // Reopen, move to 2025 and March: still clamped and committed.
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let year = tree.by_label("2025").expect("2025");
    assert!(core.component_event(year, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let march = tree.by_label("March").expect("March");
    assert!(core.component_event(march, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let accept = tree.by_label("Accept").unwrap();
    assert!(core.component_event(accept, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=2"));
    assert!(tree.has_text("March"));
    assert!(tree.has_text("28"));
    assert!(tree.has_text("2025"));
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
    let month = tree.by_label("Month").unwrap();
    key(&mut core, month, "ArrowDown");
    commit(&mut core, &mut tree);
    // December wraps to January.
    assert!(tree.has_text("January"));
    let day = tree.by_label("Day").unwrap();
    key(&mut core, day, "Home");
    commit(&mut core, &mut tree);
    assert!(tree.has_text("1"));
    key(&mut core, day, "End");
    commit(&mut core, &mut tree);
    assert!(tree.has_text("31"));
    key(&mut core, month, "Enter");
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    assert!(tree.has_text("January"));
    assert!(tree.has_text("31"));
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
}

#[test]
fn arrow_keys_move_focus_between_columns() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let month = tree.by_label("Month").unwrap();
    key(&mut core, month, "ArrowRight");
    commit(&mut core, &mut tree);
    let day = tree.by_label("Day").unwrap();
    key(&mut core, day, "ArrowDown");
    commit(&mut core, &mut tree);
    assert!(tree.has_text("30"));
    key(&mut core, day, "ArrowLeft");
    commit(&mut core, &mut tree);
    key(&mut core, month, "ArrowUp");
    commit(&mut core, &mut tree);
    assert!(tree.has_text("November"));
}

#[component]
fn HiddenFields() -> impl IntoElement {
    fluent_date_picker(
        Some(ymd(2026, 12, 29)),
        DatePickerSettings {
            today: ymd(2026, 12, 29),
            month_visible: false.into(),
            ..Default::default()
        },
        |_| {},
    )
}

#[test]
fn hidden_fields_reflow_and_omit_their_text() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<HiddenFields>(|| ()));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("29"));
    assert!(tree.has_text("2026"));
    assert!(!tree.has_text("December"));
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.by_label("Day").is_some());
    assert!(tree.by_label("Year").is_some());
    assert!(tree.by_label("Month").is_none());
    assert!(tree.by_label("December").is_none());
}

#[component]
fn Chinese() -> impl IntoElement {
    fluent_date_picker(
        None::<CalendarDate>,
        DatePickerSettings {
            today: ymd(2026, 12, 29),
            language: CalendarLanguage::Chinese.into(),
            ..DatePickerSettings::default()
                .year_range(Some(ymd(2025, 1, 1)), Some(ymd(2027, 12, 31)))
        },
        |_| {},
    )
}

#[test]
fn chinese_locale_orders_year_month_day_and_uses_chinese_placeholders() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Chinese>(|| ()));
    commit(&mut core, &mut tree);
    for placeholder in ["年", "月", "日"] {
        assert!(tree.has_text(placeholder), "missing {placeholder}");
    }
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.by_label("年").is_some());
    assert!(tree.by_label("月").is_some());
    assert!(tree.by_label("日").is_some());
    assert!(tree.has_text("2026"));
    assert!(tree.has_text("12月"));
}

#[component]
fn DisabledPicker() -> impl IntoElement {
    let date = signal(Some(ymd(2026, 12, 29)));
    fluent_date_picker(
        date,
        DatePickerSettings {
            today: ymd(2026, 12, 29),
            disabled: true.into(),
            ..Default::default()
        },
        move |d| date.set(d),
    )
}

#[test]
fn disabled_field_does_not_open() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<DisabledPicker>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert_eq!(tree.disabled(trigger), Some(true));
    core.component_event(trigger, EventKind::Press, &EventPayload::None);
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
    assert!(tree.by_label("Accept").is_none());
}

#[component]
fn Ranged() -> impl IntoElement {
    let date = signal(Some(ymd(2024, 6, 15)));
    let calls = signal(0);
    let settings = DatePickerSettings {
        today: ymd(2026, 12, 29),
        ..DatePickerSettings::default().year_range(Some(ymd(2025, 6, 1)), Some(ymd(2027, 6, 1)))
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_date_picker(date, settings, move |d| {
            calls.update(|n| *n += 1);
            date.set(d);
        }))
}

#[test]
fn out_of_range_date_is_reported_clamped_to_year_bounds() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Ranged>(|| ()));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("calls=1"));
    assert!(tree.has_text("2025"));
    assert!(tree.has_text("January"));
    assert!(tree.has_text("1"));
}

#[component]
fn InvalidRange() -> impl IntoElement {
    let date = signal(Option::<CalendarDate>::None);
    let calls = signal(0);
    let settings = DatePickerSettings {
        today: ymd(2026, 12, 29),
        ..DatePickerSettings::default().year_range(Some(ymd(2027, 1, 1)), Some(ymd(2026, 1, 1)))
    };
    view()
        .child(text(move || {
            SharedString::from(format!("calls={}", calls.get()))
        }))
        .child(fluent_date_picker(date, settings, move |d| {
            calls.update(|n| *n += 1);
            date.set(d);
        }))
}

#[test]
fn invalid_year_range_leaves_selectors_empty_and_accept_is_noop() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<InvalidRange>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger), Some(Some(true)));
    assert!(tree.by_label("Accept").is_some());
    assert!(tree.by_label("December").is_none());
    assert!(tree.by_label("2026").is_none());
    let accept = tree.by_label("Accept").unwrap();
    assert!(core.component_event(accept, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(!tree.has_text("calls=1"));
    assert_eq!(tree.expanded(trigger), Some(Some(false)));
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
    let month = tree.by_label("Month").expect("month column");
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
    assert!(core.component_event(month, EventKind::MouseEnter, &mouse(20.0, 100.0)));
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
    assert!(core.component_event(month, EventKind::MouseMove, &mouse(20.0, 10.0)));
    commit(&mut core, &mut tree);
    assert!(tree.by_label("Previous").is_some());
    assert!(tree.by_label("Next").is_some());

    // Pressing Next steps the column and keeps the buttons mounted.
    assert!(core.component_event(next, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.selected_names().iter().any(|name| name == "January"));
    assert!(tree.by_label("Previous").is_some());

    assert!(core.component_event(month, EventKind::MouseLeave, &mouse(-1.0, -1.0)));
    commit(&mut core, &mut tree);
    assert!(tree.by_label("Previous").is_none());
    assert!(tree.by_label("Next").is_none());
}

#[test]
fn picker_flyout_open_transition_matches_winui() {
    // WinUI PickerFlyoutThemeTransition with OpenedLength 398 and
    // OffsetFromCenter -20.5: open starts at the 50% band and expands to
    // 2 * (0.5 + |offset| / length). Closing has no motion: the flyout
    // unmounts on the next commit.
    assert_eq!(OPEN_MS, 250.0);
    assert!((OPEN_INITIAL_SCALE - 0.5).abs() < 1e-6);
    assert!((OPEN_FINAL_SCALE - 1.103_015_1).abs() < 1e-5);

    let start = frame_at_open(OPEN_INITIAL_SCALE, 0.0, OFFSET_FROM_CENTER);
    assert_eq!(start.scale, 0.5);
    assert_eq!(start.opacity, 1.0);
    assert!(start.clipped);
    let mid = frame_at_open(OPEN_INITIAL_SCALE, 125.0, OFFSET_FROM_CENTER);
    assert!(mid.scale > 0.5 && mid.scale < OPEN_FINAL_SCALE);
    assert_eq!(mid.opacity, 1.0);
    assert_eq!(
        frame_at_open(OPEN_INITIAL_SCALE, 250.0, OFFSET_FROM_CENTER),
        PickerFrame::OPEN_END
    );
}

#[test]
fn month_wrap_steps_animate_in_both_directions() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Interactive>(|| ()));
    commit(&mut core, &mut tree);
    let trigger = tree.trigger().unwrap();
    assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let month = tree.by_label("Month").expect("month column");
    let mouse = |x: f32, y: f32| {
        EventPayload::Mouse(MouseEvent::new(
            point(px(x), px(y)),
            point(px(x), px(y)),
            Modifiers::default(),
            None,
        ))
    };
    assert!(core.component_event(month, EventKind::MouseEnter, &mouse(20.0, 100.0)));
    commit(&mut core, &mut tree);
    let next = tree.by_label("Next").expect("Next button");
    let previous = tree.by_label("Previous").expect("Previous button");

    // Preview starts at December 2026 (visual index 23). Next wraps to
    // January in the third copy and must animate rather than jump.
    let step = |core: &mut Core<ApproxTextEngine>, tree: &mut Tree, button: u32| {
        tree.timings.clear();
        tree.sets.clear();
        assert!(core.component_event(button, EventKind::Press, &EventPayload::None));
        commit(core, tree);
    };
    step(&mut core, &mut tree, next);
    assert!(tree.selected_names().iter().any(|name| name == "January"));
    assert_eq!(tree.timings, vec![(-802.5, 180.0)]);
    // While the column scrolls, the selected row must not carry the grey
    // hover-like fill outside the fixed highlight.
    let selected_rows: Vec<u32> = tree
        .state
        .iter()
        .filter(|(_, state)| state.selected)
        .filter_map(|(id, _)| (tree.labels.get(id)?.as_deref() == Some("January")).then_some(*id))
        .collect();
    assert_eq!(selected_rows.len(), 1);
    for id in selected_rows {
        let alpha = tree.background(id).map_or(0.0, |c| c.to_f64().3);
        assert_eq!(alpha, 0.0, "selected row fill is visible during scroll");
    }

    // January -> December wraps backwards through the first copy and animates.
    step(&mut core, &mut tree, previous);
    assert!(tree.selected_names().iter().any(|name| name == "December"));
    assert_eq!(tree.timings, vec![(-762.5, 180.0)]);

    // December -> January -> February: the ordinary step still animates.
    step(&mut core, &mut tree, next);
    assert_eq!(tree.timings, vec![(-802.5, 180.0)]);
    step(&mut core, &mut tree, next);
    assert!(tree.selected_names().iter().any(|name| name == "February"));
    assert_eq!(tree.timings, vec![(-842.5, 180.0)]);
}
