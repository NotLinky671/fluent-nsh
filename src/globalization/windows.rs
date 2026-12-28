use super::{CalendarIdentifier, Parts};
use chrono::NaiveDate;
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

pub(super) struct Native {
    calendar: Calendar,
    title: DateTimeFormatter,
    year: DateTimeFormatter,
    first_weekday: u32,
    weekdays: [String; 7],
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
        let (first_weekday, weekdays) = week_info(tag)?;
        Some(Self {
            calendar,
            title: formatter(h!("month year"))?,
            year,
            first_weekday,
            weekdays,
        })
    }

    pub(super) fn parts(&self, d: NaiveDate) -> Option<Parts> {
        // WinRT counts 100 ns ticks from 1601-01-01 UTC, including negative dates.
        let epoch = NaiveDate::from_ymd_opt(1601, 1, 1)?;
        let noon = DateTime {
            UniversalTime: ((d - epoch).num_days() * 86_400 + 43_200).checked_mul(10_000_000)?,
        };
        self.calendar.SetDateTime(noon).ok()?;
        let format = |formatter: &DateTimeFormatter| {
            // Windows inserts left-to-right marks between fields even in English titles.
            formatter
                .FormatUsingTimeZone(noon, h!("UTC"))
                .ok()
                .map(|text| text.to_string_lossy().replace('\u{200e}', ""))
        };
        Some(Parts {
            year: self.calendar.Year().ok()?,
            month: self.calendar.Month().ok()?.try_into().ok()?,
            day: self.calendar.Day().ok()?.try_into().ok()?,
            title: format(&self.title)?,
            year_label: format(&self.year)?,
            month_label: self.calendar.MonthAsSoloString(0).ok()?.to_string_lossy(),
            day_label: self.calendar.DayAsString().ok()?.to_string_lossy(),
        })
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
