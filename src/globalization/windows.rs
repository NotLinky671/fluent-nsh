use super::{CalendarIdentifier, DateField, DateOrder, Parts, TimeField, TimeOrder};
use chrono::{NaiveDate, NaiveTime, Timelike};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Foundation::DateTime,
    Globalization::{
        Calendar, CalendarIdentifiers, ClockIdentifiers, DateTimeFormatting::DateTimeFormatter,
    },
    Win32::Globalization::{
        GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK, LOCALE_SSHORTESTDAYNAME1, ResolveLocaleName,
    },
    core::{HSTRING, PCWSTR, h},
};
use windows_collections::IVectorView;

pub(super) struct Native {
    calendar: Calendar,
    languages: IVectorView<HSTRING>,
    region: HSTRING,
    system: HSTRING,
    clock: HSTRING,
    short_date: DateTimeFormatter,
    title: DateTimeFormatter,
    year: DateTimeFormatter,
    custom: RefCell<HashMap<String, DateTimeFormatter>>,
    first_weekday: u32,
    weekdays: [String; 7],
    default_twelve_hour: bool,
}

impl Native {
    pub(super) fn new(tag: Option<&str>, id: CalendarIdentifier) -> Option<Self> {
        let defaults = DateTimeFormatter::ShortDate().ok()?;
        let languages = match tag {
            Some(tag) => vec![HSTRING::from(tag)].into(),
            None => defaults.Languages().ok()?,
        };
        let system = match id {
            CalendarIdentifier::Gregorian => CalendarIdentifiers::Gregorian(),
            CalendarIdentifier::Thai => CalendarIdentifiers::Thai(),
            CalendarIdentifier::Hebrew => CalendarIdentifiers::Hebrew(),
            CalendarIdentifier::Hijri => CalendarIdentifiers::Hijri(),
            CalendarIdentifier::Persian => CalendarIdentifiers::Persian(),
            CalendarIdentifier::UmAlQura => CalendarIdentifiers::UmAlQura(),
        }
        .ok()?;
        let clock = ClockIdentifiers::TwentyFourHour().ok()?;
        let calendar =
            Calendar::CreateCalendarWithTimeZone(&languages, &system, &clock, h!("UTC")).ok()?;
        let region = defaults.GeographicRegion().ok()?;
        let formatter = |template: &HSTRING| {
            DateTimeFormatter::CreateDateTimeFormatterContext(
                template, &languages, &region, &system, &clock,
            )
            .ok()
        };
        let mut year = formatter(h!("year.full"))?;
        if id != CalendarIdentifier::Gregorian {
            // Preserve the locale's year pattern and avoid repeating an existing era.
            let pattern = year.Patterns().ok()?.GetAt(0).ok()?.to_string_lossy();
            if !pattern.contains("{era.") {
                year = formatter(&HSTRING::from(format!("{pattern} {{era.abbreviated}}")))?;
            }
        }
        let short_date = formatter(h!("shortdate"))?;
        let title = formatter(h!("month year"))?;
        let (first_weekday, weekdays) = week_info(tag)?;
        let default_twelve_hour =
            DateTimeFormatter::CreateDateTimeFormatter(h!("{hour.integer(1)}"))
                .ok()
                .and_then(|f| f.Clock().ok())
                .is_some_and(|clock| clock.to_string_lossy() == "12HourClock");
        Some(Self {
            calendar,
            languages,
            region,
            system,
            clock,
            short_date,
            title,
            year,
            custom: RefCell::default(),
            first_weekday,
            weekdays,
            default_twelve_hour,
        })
    }

    fn time_date(time: NaiveTime) -> Option<DateTime> {
        let epoch = NaiveDate::from_ymd_opt(1601, 1, 1)?;
        let date = NaiveDate::from_ymd_opt(2011, 7, 15)?;
        let seconds = (date - epoch).num_days() * 86_400
            + i64::from(time.hour()) * 3_600
            + i64::from(time.minute()) * 60
            + i64::from(time.second());
        Some(DateTime {
            UniversalTime: seconds.checked_mul(10_000_000)?,
        })
    }

    pub(super) fn default_twelve_hour(&self) -> bool {
        self.default_twelve_hour
    }

    pub(super) fn format_time(
        &self,
        time: NaiveTime,
        template: &str,
        twelve: bool,
    ) -> Option<String> {
        let clock = if twelve {
            ClockIdentifiers::TwelveHour().ok()?
        } else {
            ClockIdentifiers::TwentyFourHour().ok()?
        };
        let formatter = DateTimeFormatter::CreateDateTimeFormatterContext(
            &HSTRING::from(template),
            &self.languages,
            &self.region,
            &self.system,
            &clock,
        )
        .ok()?;
        self.format_with(&formatter, Self::time_date(time)?)
    }

    pub(super) fn date_order(&self) -> Option<DateOrder> {
        let formatter = DateTimeFormatter::CreateDateTimeFormatterContext(
            h!("day month.full year"),
            &self.languages,
            &self.region,
            &self.system,
            &self.clock,
        )
        .ok()?;
        let pattern = formatter.Patterns().ok()?.GetAt(0).ok()?.to_string_lossy();
        let rtl = pattern.starts_with('\u{200f}');
        let at = |needle: &str| pattern.find(needle).unwrap_or(usize::MAX);
        let mut fields = [
            (at("{day"), DateField::Day),
            (at("{month"), DateField::Month),
            (at("{year"), DateField::Year),
        ];
        if fields.iter().any(|(position, _)| *position == usize::MAX) {
            return None;
        }
        fields.sort_by_key(|(position, _)| *position);
        Some(DateOrder {
            fields: [fields[0].1, fields[1].1, fields[2].1],
            rtl,
        })
    }

    pub(super) fn time_order(&self, twelve: bool) -> Option<TimeOrder> {
        let clock = if twelve {
            ClockIdentifiers::TwelveHour().ok()?
        } else {
            ClockIdentifiers::TwentyFourHour().ok()?
        };
        let formatter = DateTimeFormatter::CreateDateTimeFormatterContext(
            h!("hour minute"),
            &self.languages,
            &self.region,
            &self.system,
            &clock,
        )
        .ok()?;
        let pattern = formatter.Patterns().ok()?.GetAt(0).ok()?.to_string_lossy();
        let month = DateTimeFormatter::CreateDateTimeFormatterContext(
            h!("month.full"),
            &self.languages,
            &self.region,
            &self.system,
            &clock,
        )
        .ok()?;
        let rtl = month
            .Patterns()
            .ok()?
            .GetAt(0)
            .ok()?
            .to_string_lossy()
            .starts_with('\u{200f}');
        let at = |needle: &str| pattern.find(needle).unwrap_or(usize::MAX);
        let mut fields = [
            (at("{hour"), TimeField::Hour),
            (at("{minute"), TimeField::Minute),
            (at("{period"), TimeField::Period),
        ];
        if fields[0].0 == usize::MAX || fields[1].0 == usize::MAX {
            return None;
        }
        fields.sort_by_key(|(position, _)| *position);
        Some(TimeOrder {
            fields: [fields[0].1, fields[1].1, fields[2].1],
            rtl,
        })
    }

    fn noon(d: NaiveDate) -> Option<DateTime> {
        // WinRT counts 100 ns ticks from 1601-01-01 UTC, including negative dates.
        let epoch = NaiveDate::from_ymd_opt(1601, 1, 1)?;
        Some(DateTime {
            UniversalTime: ((d - epoch).num_days() * 86_400 + 43_200).checked_mul(10_000_000)?,
        })
    }

    fn format_with(&self, formatter: &DateTimeFormatter, noon: DateTime) -> Option<String> {
        // Windows inserts left-to-right marks between fields even in English titles.
        formatter
            .FormatUsingTimeZone(noon, h!("UTC"))
            .ok()
            .map(|text| text.to_string_lossy().replace('\u{200e}', ""))
    }

    pub(super) fn parts(&self, d: NaiveDate) -> Option<Parts> {
        let noon = Self::noon(d)?;
        self.calendar.SetDateTime(noon).ok()?;
        Some(Parts {
            year: self.calendar.Year().ok()?,
            month: self.calendar.Month().ok()?.try_into().ok()?,
            day: self.calendar.Day().ok()?.try_into().ok()?,
            title: self.format_with(&self.title, noon)?,
            year_label: self.format_with(&self.year, noon)?,
            month_label: self.calendar.MonthAsSoloString(0).ok()?.to_string_lossy(),
            day_label: self.calendar.DayAsString().ok()?.to_string_lossy(),
        })
    }

    pub(super) fn format(&self, d: NaiveDate, template: Option<&str>) -> Option<String> {
        let noon = Self::noon(d)?;
        let template = template.filter(|t| !t.is_empty());
        let Some(template) = template else {
            return self.format_with(&self.short_date, noon);
        };
        if let Some(formatter) = self.custom.borrow().get(template) {
            return self.format_with(formatter, noon);
        }
        let formatter = DateTimeFormatter::CreateDateTimeFormatterContext(
            &HSTRING::from(template),
            &self.languages,
            &self.region,
            &self.system,
            &self.clock,
        )
        .ok()?;
        let text = self.format_with(&formatter, noon)?;
        let mut cache = self.custom.borrow_mut();
        if cache.len() >= 16 {
            cache.clear();
        }
        cache.insert(template.to_owned(), formatter);
        Some(text)
    }

    pub(super) fn first_weekday(&self) -> u32 {
        self.first_weekday
    }

    pub(super) fn weekdays(&self) -> [String; 7] {
        self.weekdays.clone()
    }
}

fn week_info(tag: Option<&str>) -> Option<(u32, [String; 7])> {
    let mut name = [0; 85]; // LOCALE_NAME_MAX_LENGTH, including the terminator.
    let locale = match tag {
        Some(tag) => {
            // SAFETY: ResolveLocaleName writes a terminated name into the supplied slice.
            if unsafe { ResolveLocaleName(&HSTRING::from(tag), Some(&mut name)) } == 0 {
                return None;
            }
            PCWSTR(name.as_ptr())
        }
        None => PCWSTR::null(), // LOCALE_NAME_USER_DEFAULT
    };
    let info = |field| {
        let mut value = [0; 32];
        // SAFETY: name lives through all calls, and a null locale selects the user default.
        let len = unsafe { GetLocaleInfoEx(locale, field, Some(&mut value)) };
        if len <= 1 {
            return None;
        }
        String::from_utf16(&value[..len as usize - 1]).ok()
    };
    // NLS numbers both the first day and the weekday names from Monday.
    let first = info(LOCALE_IFIRSTDAYOFWEEK)?.parse::<u32>().ok()?;
    let mut weekdays = [const { String::new() }; 7];
    for day in 0..7 {
        weekdays[((day + 1) % 7) as usize] = info(LOCALE_SSHORTESTDAYNAME1 + day)?;
    }
    Some(((first + 1) % 7, weekdays))
}
