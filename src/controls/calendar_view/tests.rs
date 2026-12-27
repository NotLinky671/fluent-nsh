use super::*;
use nsh_core::animation::{Driver, sample_driver};
fn month(y: i32, m: u32, d: u32) -> Page {
    Page {
        date: CalendarDate::from_ymd_opt(y, m, d).unwrap(),
        mode: Mode::Month,
    }
}

#[test]
fn gallery_grid_spans_two_years() {
    let p = month(2026, 12, 26);
    assert_eq!(p.title(CalendarLanguage::English, 0), "December 2026");
    assert_eq!(p.item(0, 0), month(2026, 11, 29).date);
    assert_eq!(p.item(2, 0), date(2026, 12));
    assert_eq!(p.item(27, 0), p.date);
    assert_eq!(p.item(41, 0), month(2027, 1, 9).date);
    assert_eq!(p.step(1), month(2027, 1, 26));
}
#[test]
fn zoom_preserves_day_until_shorter_month() {
    let p = month(2024, 2, 29);
    let decade = p.up().up();
    assert_eq!(decade.step(1).date.year(), 2034);
    let year = decade.down(decade.item(6, 0));
    assert_eq!(year, month(2025, 2, 28).up());
    assert_eq!(year.down(year.item(11, 0)), month(2025, 12, 28));
    assert_eq!(month(2024, 1, 31).step(1), p);
    assert_eq!(month(1, 1, 1).step(-1), month(1, 1, 1));
    assert_eq!(month(9999, 12, 31).step(1), month(9999, 12, 31));
}
#[test]
fn thai_decades_align_on_displayed_years() {
    let p = month(2026, 12, 26);
    let offset = CalendarIdentifier::Thai.offset();
    assert_eq!(p.title(CalendarLanguage::Chinese, offset), "2569年12月");
    assert_eq!(p.up().up().item(10, offset).year(), 2026);
    assert_eq!(
        p.up().up().step(1).title(CalendarLanguage::English, offset),
        "2570 – 2579"
    );
}
#[test]
fn proposals_toggle_replace_and_preserve_unrelated_days() {
    use CalendarSelectionMode::*;
    let a = date(2026, 1);
    let b = date(2026, 3);
    assert!(proposal(None, vec![], a).is_none());
    assert_eq!(proposal(Single, vec![a], b), Some(vec![b]));
    assert_eq!(proposal(Single, vec![b], b), Some(vec![]));
    assert_eq!(proposal(Multiple, vec![a], b), Some(vec![a, b]));
    assert_eq!(proposal(Multiple, vec![a, b], a), Some(vec![b]));
}
#[test]
fn sample_forward_reverse_zoom_and_reduced_motion() {
    let page = month(2026, 12, 26);
    for (a, b, i, start, end, ms) in [
        (page, page.step(1), 3, 40., 0., 200.),
        (page, page.step(-1), 3, -40., 0., 200.),
        (page, page.up(), 2, 1.29, 1., 350.),
        (page.up(), page, 2, 0.84, 1., 350.),
        (page, page.up(), 0, 0., 1., 167.),
        (page, page.up(), 1, 0., 1., 350.),
    ] {
        let (from, to, duration_ms) = tracks(a, b, false)[i];
        assert_eq!((from, to, duration_ms), (start, end, ms));
        assert_eq!(tracks(a, b, true)[i], (end, end, 0.));
        let values = sample_driver(
            Driver::Timing {
                to,
                duration_ms,
                easing: CURVE,
                delay_ms: 0.,
                frame_rate: None,
            },
            from,
            0.01,
            50,
        );
        let mid = values.len() / 2;
        println!(
            "{ms}ms: {from}, 10ms {}, {}ms {}, final {:?}",
            values[1],
            mid * 10,
            values[mid],
            values.last()
        );
        assert_eq!(values[0], start);
        assert_eq!(values.last(), Some(&end));
        assert!(
            values
                .windows(2)
                .all(|v| (v[1] - v[0]) * (end - start) >= 0.)
        );
        assert!((0.7..0.9).contains(&((values[mid] - start) / (end - start))));
    }
}

#[component]
fn TestCalendar() -> impl IntoElement {
    let calls = signal(0);
    let selected = signal(Vec::<CalendarDate>::new());
    let settings = CalendarViewSettings {
        today: month(2026, 12, 26).date,
        ..Default::default()
    };
    view()
        .label(move || SharedString::from(format!("{} {:?}", calls.get(), selected.get())))
        .child(fluent_calendar_view(selected, settings, move |v| {
            calls.update(|n| *n += 1);
            selected.set(v)
        }))
}

#[test]
fn mounted_grid_dispatches_one_proposal_per_activation() {
    use nsh_core::{
        ApproxTextEngine, Core, EventKind, EventPayload, MountItem, Points, Size, element::Root,
    };
    let mut core = Core::new(
        ApproxTextEngine,
        Size {
            width: Points(360.),
            height: Points(420.),
        },
    );
    core.mount_root(&Root::new::<TestCalendar>(|| ()));
    let batch = core.commit().unwrap();
    let named = |items: &[MountItem], name: &str| {
        items.iter().find_map(|item| match item {
            MountItem::ViewProps { id, props }
                if props.accessibility.label.as_deref() == Some(name) =>
            {
                Some(*id)
            }
            MountItem::AccessibilityLabel { id, label: Some(l) } if &**l == name => Some(*id),
            _ => None,
        })
    };
    let day = named(&batch.items, "2026-12-26").unwrap();
    let grid = batch
        .items
        .iter()
        .find_map(|item| match item {
            MountItem::Frame { id, frame }
                if frame.size.height.0 == 284. && core.key_interest(*id) =>
            {
                Some(*id)
            }
            _ => None,
        })
        .unwrap();
    assert!(core.component_event(day, EventKind::Press, &EventPayload::None));
    assert!(named(&core.commit().unwrap().items, "1 [2026-12-26]").is_some());
    for key in ["ArrowRight", "Enter"] {
        let mut event = KeyEvent::default();
        event.key = key.into();
        event.default_prevented = true;
        assert!(core.component_event(grid, EventKind::KeyDown, &EventPayload::Key(event)));
    }
    assert!(named(&core.commit().unwrap().items, "2 [2026-12-27]").is_some());
}
