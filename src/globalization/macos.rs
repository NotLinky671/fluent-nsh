use super::{CalendarIdentifier, FormatPart, Parts, parse_template};
use chrono::NaiveDate;
use nsh_platform_macos::objc2::rc::Retained;
use objc2_foundation::{
    NSCalendar, NSCalendarIdentifierBuddhist, NSCalendarIdentifierGregorian,
    NSCalendarIdentifierHebrew, NSCalendarIdentifierIslamic, NSCalendarIdentifierIslamicUmmAlQura,
    NSCalendarIdentifierPersian, NSCalendarUnit, NSDate, NSDateFormatter, NSLocale, NSString,
    NSTimeZone, ns_string,
};
use std::{cell::RefCell, collections::HashMap};

pub(super) struct Native {
    calendar: Retained<NSCalendar>,
    locale: Retained<NSLocale>,
    utc: Retained<NSTimeZone>,
    short_date: Retained<NSDateFormatter>,
    title: Retained<NSDateFormatter>,
    year: Retained<NSDateFormatter>,
    month: Retained<NSDateFormatter>,
    day: Retained<NSDateFormatter>,
    custom: RefCell<HashMap<String, Retained<NSDateFormatter>>>,
    weekdays: [String; 7],
}

fn utc_noon(days_since_epoch: i32) -> Retained<NSDate> {
    NSDate::dateWithTimeIntervalSince1970((f64::from(days_since_epoch) + 0.5) * 86_400.0)
}

impl Native {
    pub(super) fn new(tag: Option<&str>, id: CalendarIdentifier) -> Option<Self> {
        // SAFETY: Foundation exports these identifiers as immutable NSString constants.
        let identifier = unsafe {
            match id {
                CalendarIdentifier::Gregorian => NSCalendarIdentifierGregorian,
                CalendarIdentifier::Thai => NSCalendarIdentifierBuddhist,
                CalendarIdentifier::Hebrew => NSCalendarIdentifierHebrew,
                CalendarIdentifier::Hijri => NSCalendarIdentifierIslamic,
                CalendarIdentifier::Persian => NSCalendarIdentifierPersian,
                CalendarIdentifier::UmAlQura => NSCalendarIdentifierIslamicUmmAlQura,
            }
        };
        let locale = match tag {
            Some(tag) => NSLocale::localeWithLocaleIdentifier(&NSString::from_str(tag)),
            None => NSLocale::currentLocale(),
        };
        let utc = NSTimeZone::timeZoneForSecondsFromGMT(0);
        let calendar = NSCalendar::calendarWithIdentifier(identifier)?;
        calendar.setLocale(Some(&locale));
        calendar.setTimeZone(&utc);

        let formatter = || {
            let formatter = NSDateFormatter::new();
            formatter.setLocale(Some(&locale));
            formatter.setCalendar(Some(&calendar));
            formatter.setTimeZone(Some(&utc));
            formatter
        };
        let short_date = formatter();
        short_date.setLocalizedDateFormatFromTemplate(ns_string!("yMd"));
        let title = formatter();
        title.setLocalizedDateFormatFromTemplate(ns_string!("yMMMM"));
        let year = formatter();
        year.setLocalizedDateFormatFromTemplate(match id {
            CalendarIdentifier::Gregorian => ns_string!("y"),
            _ => ns_string!("Gy"),
        });
        let month = formatter();
        month.setDateFormat(Some(ns_string!("LLL")));
        let day = formatter();
        day.setDateFormat(Some(ns_string!("d")));

        // ICU's short standalone weekday width gives “Su”, “Mo”, … in English.
        // The first Sunday after the Unix epoch was 1970-01-04.
        let weekday = formatter();
        weekday.setDateFormat(Some(ns_string!("cccccc")));
        let weekdays =
            std::array::from_fn(|i| weekday.stringFromDate(&utc_noon(3 + i as i32)).to_string());
        Some(Self {
            calendar,
            locale,
            utc,
            short_date,
            title,
            year,
            month,
            day,
            custom: RefCell::default(),
            weekdays,
        })
    }

    pub(super) fn parts(&self, d: NaiveDate) -> Option<Parts> {
        let date = utc_noon(d.to_epoch_days());
        let units = NSCalendarUnit::Year | NSCalendarUnit::Month | NSCalendarUnit::Day;
        let components = self.calendar.components_fromDate(units, &date);
        Some(Parts {
            year: components.year().try_into().ok()?,
            month: components.month().try_into().ok()?,
            day: components.day().try_into().ok()?,
            title: self.title.stringFromDate(&date).to_string(),
            year_label: self.year.stringFromDate(&date).to_string(),
            month_label: self.month.stringFromDate(&date).to_string(),
            day_label: self.day.stringFromDate(&date).to_string(),
        })
    }

    pub(super) fn format(&self, d: NaiveDate, template: Option<&str>) -> Option<String> {
        let date = utc_noon(d.to_epoch_days());
        let Some(template) = template else {
            return Some(self.short_date.stringFromDate(&date).to_string());
        };
        if let Some(formatter) = self.custom.borrow().get(template) {
            return Some(formatter.stringFromDate(&date).to_string());
        }
        let pattern = winui_pattern(template);
        let formatter = NSDateFormatter::new();
        formatter.setLocale(Some(&self.locale));
        formatter.setCalendar(Some(&self.calendar));
        formatter.setTimeZone(Some(&self.utc));
        formatter.setDateFormat(Some(&NSString::from_str(&pattern)));
        let text = formatter.stringFromDate(&date).to_string();
        let mut cache = self.custom.borrow_mut();
        if cache.len() >= 16 {
            cache.clear();
        }
        cache.insert(template.to_owned(), formatter);
        Some(text)
    }

    pub(super) fn first_weekday(&self) -> u32 {
        // Foundation numbers Sunday through Saturday from 1 to 7.
        self.calendar.firstWeekday() as u32 - 1
    }

    pub(super) fn weekdays(&self) -> [String; 7] {
        self.weekdays.clone()
    }
}

fn winui_pattern(template: &str) -> String {
    let mut pattern = String::new();
    for part in parse_template(template) {
        match part {
            FormatPart::Literal(text) => {
                if text.bytes().any(|b| b.is_ascii_alphabetic() || b == b'\'') {
                    pattern.push('\'');
                    pattern.push_str(&text.replace('\'', "''"));
                    pattern.push('\'');
                } else {
                    pattern.push_str(text);
                }
            }
            FormatPart::Token { name, arg } => {
                let token = match (name, arg) {
                    ("year.full", _) => "y",
                    ("year.abbreviated", _) => "yy",
                    ("month.full", _) => "LLLL",
                    ("month.abbreviated", _) => "LLL",
                    ("month.integer" | "month.numeric", Some("2")) => "MM",
                    ("month.integer" | "month.numeric", _) => "M",
                    ("day.integer" | "day.numeric", Some("2")) => "dd",
                    ("day.integer" | "day.numeric", _) => "d",
                    ("dayofweek.full", _) => "cccc",
                    ("dayofweek.abbreviated", Some("2")) => "cccccc",
                    ("dayofweek.abbreviated", _) => "ccc",
                    ("era.full", _) => "GGGG",
                    ("era.abbreviated", _) => "G",
                    ("hour.integer", Some("2")) => "HH",
                    ("hour.integer", _) => "H",
                    ("minute.integer", Some("2")) => "mm",
                    ("minute.integer", _) => "m",
                    ("second.integer", Some("2")) => "ss",
                    ("second.integer", _) => "s",
                    _ => "",
                };
                pattern.push_str(token);
            }
        }
    }
    pattern
}
