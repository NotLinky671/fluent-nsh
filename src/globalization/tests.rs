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
#[test]
fn formats_localized_short_dates_and_winui_templates() {
    let d = date(2000, 10, 21);
    let en = Calendar::for_locale(Some("en-US"), CalendarIdentifier::Gregorian);
    assert_eq!(en.format(d, None), "10/21/2000");
    assert_eq!(en.format(d, Some("")), "10/21/2000");
    let long = "{dayofweek.full}, {month.full} {day.integer}, {year.full}";
    assert_eq!(en.format(d, Some(long)), "Saturday, October 21, 2000");
    assert_eq!(
        en.format(date(2001, 1, 1), Some(long)),
        "Monday, January 1, 2001"
    );
    assert_eq!(
        en.format(d, Some("{year.full}-{month.integer(2)}-{day.integer(2)}")),
        "2000-10-21"
    );
    let zh = Calendar::for_locale(Some("zh-CN"), CalendarIdentifier::Gregorian);
    assert_eq!(zh.format(d, None), "2000/10/21");
    assert_eq!(zh.format(d, Some("{month.full}")), "10月");
    assert_eq!(zh.format(d, Some("{month.abbreviated}")), "10月");
    assert!(
        zh.format(d, Some("{year.full}年{month.integer}月{day.integer}日"))
            .contains("2000年10月21日")
    );
    let thai = Calendar::for_locale(Some("en-US"), CalendarIdentifier::Thai);
    assert!(thai.format(d, Some("{year.full}")).contains("2543"));
}
