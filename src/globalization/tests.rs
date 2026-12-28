use super::*;
fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}
#[test]
fn locale_controls_week_order_and_month_names() {
    let d = date(2026, 12, 26);
    for (tag, first, name) in [
        ("fr-FR", 1, "décembre"),
        ("de-DE", 1, "Dezember"),
        ("en-US", 0, "December"),
        ("ja-JP", 0, "12月"),
    ] {
        let cal = Calendar::for_locale(Some(tag), CalendarIdentifier::Gregorian);
        assert_eq!(cal.first_weekday(), first, "{tag}");
        let p = cal.parts(d);
        assert!(p.title.contains(name), "{tag}: {p:?}");
        assert!(cal.weekdays().iter().all(|s| !s.is_empty()));
    }
    let system = Calendar::new(CalendarLanguage::System, CalendarIdentifier::Gregorian);
    assert!(system.native.is_some());
    assert_eq!(system.parts(d).year, 2026);
}
#[test]
fn nisan_survives_the_end_of_a_hebrew_leap_year() {
    let cal = Calendar::new(CalendarLanguage::English, CalendarIdentifier::Hebrew);
    let passover = date(2024, 4, 23);
    let next = date(2025, 4, 13);
    assert_eq!(cal.shift_years(passover, 1), next);
    assert_eq!(cal.shift_years(next, -1), passover);
}
#[test]
fn native_calendars_preserve_civil_days() {
    use CalendarIdentifier::*;
    let d = date(2024, 4, 23);
    for (id, year) in [
        (Gregorian, 2024),
        (Thai, 2567),
        (Hebrew, 5784),
        (Persian, 1403),
        (Hijri, 1445),
        (UmAlQura, 1445),
    ] {
        let cal = Calendar::new(CalendarLanguage::English, id);
        let p = cal.parts(d);
        assert_eq!(p.year, year, "{id:?}: {p:?}");
        assert_eq!(cal.parts(cal.month_start(d)).day, 1);
        let start = cal.year_start(d);
        let next = cal.shift_years(start, 1);
        assert_eq!(cal.parts(next).year, year + 1, "{id:?}");
        let months = if id == Hebrew { 13 } else { 12 };
        assert_eq!(cal.shift_months(start, months), next, "{id:?}");
        assert_eq!(cal.shift_months(next, -months), start, "{id:?}");
    }
}
