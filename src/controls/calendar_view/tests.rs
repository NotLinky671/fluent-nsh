use super::*;
use nsh_core::animation::{Driver, sample_driver};
fn month(y: i32, m: u32, d: u32) -> Page {
    Page {
        date: CalendarDate::from_ymd_opt(y, m, d).unwrap(),
        mode: Mode::Month,
    }
}

#[cfg(windows)]
#[test]
fn hebrew_upper_boundary_switches_without_translation() {
    let cal = Locale::new(CalendarLanguage::English, CalendarIdentifier::Hebrew);
    let last = month(2239, 9, 29).up();
    let next = month(2239, 10, 1).up();
    assert_eq!(cal.parts(last.date).year, 5999);
    assert_eq!(cal.parts(next.date).year, 2239);
    assert_eq!(last.rows_to(next, &cal), 0);
    assert_eq!(
        transition(last, next, &cal, false, (0, 0)).tracks[3],
        (0., 0., 0.)
    );
}

#[test]
fn bounded_animation_restarts_and_reverses() {
    let cal = Locale::new(CalendarLanguage::English, CalendarIdentifier::Gregorian);
    let a = month(2026, 12, 26);
    let b = a.step(1, &cal);
    for old in [(0, 0), (12, 0), (0, 12), (6, 6)] {
        for (from, to) in [(a, b), (b, a), (a, a.up()), (a, month(2030, 1, 1))] {
            for reduced in [false, true] {
                let t = transition(from, to, &cal, reduced, old);
                assert!(t.extra.0 + t.extra.1 <= MAX_EXTRA_ROWS);
                if reduced || from.mode != to.mode || to.date.year() == 2030 {
                    assert_eq!(t.extra, (0, 0));
                    assert!(!t.resume);
                    assert_eq!(t.tracks[3], (0., 0., 0.));
                }
            }
        }
    }
    assert!(transition(b, a, &cal, false, (4, 0)).resume);
    assert!(!transition(a, b, &cal, false, (12, 0)).resume);
}

#[cfg(windows)]
#[test]
fn windows_calendar_limits_skip_translation_both_ways() {
    use CalendarIdentifier::*;
    for id in [Gregorian, Thai, Hebrew, Hijri, Persian, UmAlQura] {
        let cal = Locale::new(CalendarLanguage::English, id);
        for edge in [date(0, 12), date(10000, 1)] {
            let mut inside = date(2026, 1);
            let mut outside = edge;
            assert!(cal.is_native(inside), "{id:?}");
            assert!(!cal.is_native(outside), "{id:?} {outside}");
            while (outside - inside).num_days().abs() > 1 {
                let mid = inside + chrono::Duration::days((outside - inside).num_days() / 2);
                if cal.is_native(mid) {
                    inside = mid
                } else {
                    outside = mid
                }
            }
            for mode in [Mode::Month, Mode::Year, Mode::Decade] {
                for (a, b) in [(inside, outside), (outside, inside)] {
                    let t = transition(
                        Page { date: a, mode },
                        Page { date: b, mode },
                        &cal,
                        false,
                        (4, 3),
                    );
                    assert_eq!(t.extra, (0, 0), "{id:?} {a} {b}");
                    assert!(!t.resume);
                    assert_eq!(t.tracks[3], (0., 0., 0.));
                }
            }
        }
    }
}

#[test]
fn gallery_grid_spans_two_years() {
    let cal = &Locale::new(CalendarLanguage::English, CalendarIdentifier::Gregorian);
    let p = month(2026, 12, 26);
    assert_eq!(p.title(cal), "December 2026");
    assert_eq!(p.item(0, cal), month(2026, 11, 29).date);
    assert_eq!(p.item(2, cal), date(2026, 12));
    assert_eq!(p.item(27, cal), p.date);
    assert_eq!(p.item(41, cal), month(2027, 1, 9).date);
    assert_eq!(p.step(1, cal), month(2027, 1, 26));
}
#[test]
fn zoom_preserves_day_until_shorter_month() {
    let cal = &Locale::new(CalendarLanguage::English, CalendarIdentifier::Gregorian);
    let p = month(2024, 2, 29);
    let decade = p.up().up();
    assert_eq!(decade.step(1, cal).date.year(), 2034);
    let year = decade.down(decade.item(7, cal), cal);
    assert_eq!(year, month(2025, 2, 28).up());
    assert_eq!(year.down(year.item(11, cal), cal), month(2025, 12, 28));
    assert_eq!(month(2024, 1, 31).step(1, cal), p);
    assert_eq!(month(1, 1, 1).step(-1, cal), month(1, 1, 1));
    assert_eq!(month(9999, 12, 31).step(1, cal), month(9999, 12, 31));
}
#[test]
fn thai_decades_align_on_displayed_years() {
    let p = month(2026, 12, 26);
    let cal = &Locale::new(CalendarLanguage::Chinese, CalendarIdentifier::Thai);
    assert!(p.title(cal).contains("2569"));
    assert_eq!(p.up().up().item(11, cal).year(), 2026);
    assert_eq!(p.up().up().step(1, cal).title(cal), "2570 - 2579");
}
#[test]
fn localized_pages_keep_the_civil_date_and_align_week_and_month_rows() {
    let page = month(2024, 4, 23);
    let french = Locale::new(
        CalendarLanguage::Tag("fr-FR"),
        CalendarIdentifier::Gregorian,
    );
    assert_eq!(page.item(0, &french), date(2024, 4));
    let hebrew = Locale::new(CalendarLanguage::English, CalendarIdentifier::Hebrew);
    let year = page.up();
    let next = year.step(1, &hebrew);
    let rows = year.rows_to(next, &hebrew);
    for i in 0..16 {
        assert_eq!(year.item(i, &hebrew), next.item(i - rows * 4, &hebrew));
    }
    let active = (0..16)
        .map(|i| year.item(i, &hebrew))
        .find(|&d| year.matches(d, &hebrew))
        .unwrap();
    assert_eq!(year.down(active, &hebrew), page);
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
    let cal = &Locale::new(CalendarLanguage::English, CalendarIdentifier::Gregorian);
    let page = month(2026, 12, 26);
    for (a, b, i, start, end, ms) in [
        (page, page.step(1, cal), 3, 160., 0., 300.),
        (page, page.step(-1, cal), 3, -160., 0., 300.),
        (page.up(), page.up().step(1, cal), 3, 210., 0., 300.),
        (
            page.up().up(),
            page.up().up().step(1, cal),
            3,
            210.,
            0.,
            300.,
        ),
        (
            page.up().up(),
            page.up().up().step(-1, cal),
            3,
            -140.,
            0.,
            300.,
        ),
        (page, page.up(), 2, 1.29, 1., 350.),
        (page.up(), page, 2, 0.84, 1., 350.),
        (page, page.up(), 0, 0., 1., 167.),
        (page, page.up(), 1, 0., 1., 350.),
    ] {
        let (from, to, duration_ms) = transition(a, b, cal, false, (0, 0)).tracks[i];
        assert_eq!((from, to, duration_ms), (start, end, ms));
        assert_eq!(
            transition(a, b, cal, true, (0, 0)).tracks[i],
            (end, end, 0.)
        );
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

#[test]
fn gallery_scopes_are_continuous_across_pages() {
    let cal = &Locale::new(CalendarLanguage::English, CalendarIdentifier::Gregorian);
    let dec = month(2026, 12, 26);
    let year = dec.up();
    assert_eq!(year.item(15, cal), date(2027, 4));
    assert_eq!(year.down(year.item(12, cal), cal), month(2027, 1, 26));
    assert!(!year.matches(date(2027, 12), cal));
    let decade = year.up();
    assert_eq!(decade.item(0, cal), date(2018, 1));
    assert_eq!(decade.item(15, cal), date(2033, 1));
    assert!(decade.matches(date(2026, 1), cal));
    for p in [dec, year, decade, month(2026, 8, 1)] {
        for n in [-1, 1] {
            let target = p.step(n, cal);
            let rows = p.rows_to(target, cal);
            let cols = if p.mode == Mode::Month { 7 } else { 4 };
            for i in 0..cols * 4 {
                assert_eq!(p.item(i, cal), target.item(i - rows * cols, cal));
            }
        }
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

#[component]
fn ChineseCalendar() -> impl IntoElement {
    fluent_calendar_view(
        Vec::<CalendarDate>::new(),
        CalendarViewSettings {
            today: month(2026, 12, 26).date,
            language: CalendarLanguage::Chinese.into(),
            ..Default::default()
        },
        |_| {},
    )
}

#[test]
fn calendar_text_weights_follow_language() {
    use nsh_core::{ApproxTextEngine, Core, MountItem, Points, Size, element::Root};
    for (root, heading, weights) in [
        (Root::new::<TestCalendar>(|| ()), "December 2026", vec![600]),
        (
            Root::new::<ChineseCalendar>(|| ()),
            "2026年12月",
            vec![600, 400, 600, 400],
        ),
    ] {
        let mut core = Core::new(
            ApproxTextEngine,
            Size {
                width: Points(360.),
                height: Points(420.),
            },
        );
        core.mount_root(&root);
        let batch = core.commit().unwrap();
        let runs = |name: &str| {
            batch
                .items
                .iter()
                .find_map(|item| match item {
                    MountItem::Text { text, .. } if text.text == name => Some(
                        text.spans
                            .iter()
                            .map(|s| s.style.font_weight)
                            .collect::<Vec<_>>(),
                    ),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        assert_eq!(runs(heading), weights);
        if heading == "December 2026" {
            for name in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] {
                assert_eq!(runs(name), [600]);
            }
        }
    }
}

fn named(items: &[nsh_core::MountItem], name: &str) -> Option<nsh_core::NodeId> {
    use nsh_core::MountItem;
    items.iter().find_map(|item| match item {
        MountItem::ViewProps { id, props }
            if props.accessibility.label.as_deref() == Some(name) =>
        {
            Some(*id)
        }
        MountItem::AccessibilityLabel { id, label: Some(l) } if &**l == name => Some(*id),
        _ => None,
    })
}

#[cfg(windows)]
#[component]
fn HebrewBoundaryCalendar() -> impl IntoElement {
    fluent_calendar_view(
        Vec::<CalendarDate>::new(),
        CalendarViewSettings {
            today: month(2239, 9, 29).date,
            identifier: CalendarIdentifier::Hebrew.into(),
            ..Default::default()
        },
        |_| panic!("choosing a year must not change selection"),
    )
}

#[cfg(windows)]
#[test]
fn decade_click_opens_the_fallback_year_at_the_cells_civil_date() {
    use nsh_core::{ApproxTextEngine, Core, EventKind, EventPayload, Points, Size, element::Root};
    let cal = Locale::new(CalendarLanguage::English, CalendarIdentifier::Hebrew);
    let start = month(2239, 9, 29);
    let decade = start.up().up();
    let target = (0..16)
        .map(|i| decade.item(i, &cal))
        .find(|&d| !cal.is_native(d))
        .unwrap();
    assert_eq!(cal.parts(target).year, 2239);
    let year = decade.down(target, &cal);
    assert_eq!(
        year,
        Page {
            date: target,
            mode: Mode::Year
        }
    );
    assert_eq!(year.up().down(start.date, &cal), start.up());

    let mut core = Core::new(
        ApproxTextEngine,
        Size {
            width: Points(360.),
            height: Points(420.),
        },
    );
    core.mount_root(&Root::new::<HebrewBoundaryCalendar>(|| ()));
    let initial = core.commit().unwrap();
    let header = named(&initial.items, &start.title(&cal)).unwrap();
    assert!(core.component_event(header, EventKind::Press, &EventPayload::None));
    core.commit().unwrap();
    assert!(core.component_event(header, EventKind::Press, &EventPayload::None));
    let batch = core.commit().unwrap();
    let cell =
        named(&batch.items, &cal.parts(target).year_label).expect("missing fallback year cell");
    assert!(core.component_event(cell, EventKind::Press, &EventPayload::None));
    let opened = core.commit().unwrap();
    assert_eq!(named(&opened.items, &year.title(&cal)), Some(header));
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
    let day = named(&batch.items, "2026-12-26").unwrap();
    let ordinary = named(&batch.items, "2026-12-12").unwrap();
    let style = |items: &[MountItem], node| {
        items
            .iter()
            .find_map(|item| match item {
                MountItem::ViewStyle { id, style } if *id == node => Some((
                    style.background_color,
                    style.borders.colors[0],
                    style.borders.widths.top.0,
                    style.border_radius.0,
                )),
                _ => None,
            })
            .unwrap()
    };
    let rest = style(&batch.items, day);
    assert_eq!((rest.2, rest.3), (0., 19.));
    for label in ["Previous", "Next"] {
        let button = named(&batch.items, label).unwrap();
        assert!(batch.items.iter().any(|item|matches!(item, MountItem::Frame {id,frame} if *id==button && frame.size.width.0==32. && frame.size.height.0==34.)));
    }
    for id in [day, ordinary] {
        core.set_states(id, nsh_core::tailwind::state::HOVERED);
        let hover = style(&core.commit().unwrap().items, id);
        assert_ne!(hover.0, style(&batch.items, id).0);
        assert_eq!(hover.1, rest.1, "hover must keep the transparent edge");
        core.set_states(id, 0);
        assert_eq!(
            style(&core.commit().unwrap().items, id),
            style(&batch.items, id)
        );
    }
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
    let clicked = core.commit().unwrap();
    assert!(named(&clicked.items, "1 [2026-12-26]").is_some());
    // At 150% DPI the 1 DIP rim must be 1.5 physical pixels all around.
    // Inspect a single drawing, including the brushes after hover and leave.
    use nsh_core::canvas::{CanvasOp, Num, Paint, PathOp};
    let disks = |items: &[MountItem]| {
        items
            .iter()
            .find_map(|item| {
                let MountItem::Canvas { drawing, .. } = item else {
                    return None;
                };
                let mut radii = vec![];
                let mut colors = vec![];
                for op in &drawing.ops {
                    match op {
                        CanvasOp::Path(PathOp::Arc {
                            x: Num::Const(x),
                            y: Num::Const(y),
                            radius: Num::Const(r),
                            ..
                        }) => radii.push((*x, *y, *r)),
                        CanvasOp::FillStyle(Paint::Color(c)) => colors.push(*c),
                        _ => {}
                    }
                }
                if radii.is_empty() {
                    return None;
                }
                assert_eq!(radii, [(19., 19., 19.), (19., 19., 18.), (19., 19., 16.)]);
                assert_eq!(colors.len(), 3);
                Some(colors)
            })
            .expect("selected today drawing")
    };
    let initial = disks(&clicked.items);
    assert_eq!(initial[0], rest.0);
    assert_ne!(initial[1], initial[0]);
    assert_eq!(initial[2], initial[0]);
    for _ in 0..2 {
        for state in [nsh_core::tailwind::state::HOVERED, 0] {
            core.set_states(day, state);
            let colors = disks(&core.commit().unwrap().items);
            assert_eq!(colors[..2], initial[..2]);
            assert_eq!(colors[2] == initial[2], state == 0);
        }
    }
    for key in ["ArrowRight", "Enter"] {
        let mut event = KeyEvent::default();
        event.key = key.into();
        event.default_prevented = true;
        assert!(core.component_event(grid, EventKind::KeyDown, &EventPayload::Key(event)));
    }
    let selected = core.commit().unwrap();
    assert!(named(&selected.items, "2 [2026-12-27]").is_some());
    let border = style(
        &selected.items,
        named(&selected.items, "2026-12-27").unwrap(),
    );
    assert_eq!((border.1, border.2), (rest.0, 1.));
    let header = named(&batch.items, "December 2026").unwrap();
    for (active, neighbor) in [("Dec", "Nov"), ("2026", "2025")] {
        assert!(core.component_event(header, EventKind::Press, &EventPayload::None));
        let scope = core.commit().unwrap();
        let active = named(&scope.items, active).unwrap();
        let neighbor = named(&scope.items, neighbor).unwrap();
        let current = style(&scope.items, active);
        assert_eq!((current.0, current.2, current.3), (rest.0, 0., 26.));
        // A retained neighbor may not emit a style delta on zoom. Hover
        // and leave it to observe its actual resting brush on both pages.
        for id in [active, neighbor] {
            core.set_states(id, nsh_core::tailwind::state::HOVERED);
            let over = style(&core.commit().unwrap().items, id);
            assert_eq!(over.1, rest.1);
            core.set_states(id, 0);
            let baseline = style(&core.commit().unwrap().items, id);
            assert_ne!(over.0, baseline.0);
            assert_eq!(baseline.0, if id == active { rest.0 } else { rest.1 });
            assert_eq!(baseline.3, 26.);
        }
    }
}
