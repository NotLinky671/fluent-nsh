use super::{
    CalendarIdentifier, DateField, DateOrder, FormatPart, Parts, TimeField, TimeOrder,
    parse_template,
};
use chrono::{NaiveDate, NaiveTime};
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
    default_twelve_hour: bool,
    rtl: bool,
    ymd_order: bool,
    chinese: bool,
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
        let clock_formatter = formatter();
        clock_formatter.setLocalizedDateFormatFromTemplate(ns_string!("j"));
        let clock_pattern = clock_formatter.dateFormat().to_string();
        let default_twelve_hour = !clock_pattern.contains('H') && clock_pattern.contains('h');
        let identifier = locale.localeIdentifier().to_string();
        let chinese = identifier.starts_with("zh");
        let ymd_order = chinese || identifier.starts_with("ja") || identifier.starts_with("ko");
        let rtl = identifier.starts_with("ar")
            || identifier.starts_with("he")
            || identifier.starts_with("fa")
            || identifier.starts_with("ur");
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
            default_twelve_hour,
            rtl,
            ymd_order,
            chinese,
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
        let pattern = if template == "shorttime" {
            if twelve {
                "h:mm a".to_owned()
            } else {
                "HH:mm".to_owned()
            }
        } else {
            time_pattern(template, twelve)
        };
        let formatter = NSDateFormatter::new();
        formatter.setLocale(Some(&self.locale));
        formatter.setCalendar(Some(&self.calendar));
        formatter.setTimeZone(Some(&self.utc));
        formatter.setDateFormat(Some(&NSString::from_str(&pattern)));
        let date = NaiveDate::from_ymd_opt(2011, 7, 15)?.and_time(time);
        let seconds = date.and_utc().timestamp() as f64;
        let date = NSDate::dateWithTimeIntervalSince1970(seconds);
        Some(formatter.stringFromDate(&date).to_string())
    }

    pub(super) fn date_order(&self) -> Option<DateOrder> {
        let fields = if self.ymd_order {
            [DateField::Year, DateField::Month, DateField::Day]
        } else {
            [DateField::Month, DateField::Day, DateField::Year]
        };
        Some(DateOrder {
            fields,
            rtl: self.rtl,
        })
    }

    pub(super) fn time_order(&self, twelve: bool) -> Option<TimeOrder> {
        let formatter = NSDateFormatter::new();
        formatter.setLocale(Some(&self.locale));
        formatter.setCalendar(Some(&self.calendar));
        formatter.setTimeZone(Some(&self.utc));
        formatter.setLocalizedDateFormatFromTemplate(if twelve {
            ns_string!("hmm")
        } else {
            ns_string!("Hmm")
        });
        let pattern = formatter.dateFormat().to_string();
        let hour = pattern.find(['h', 'H', 'k', 'K'])?;
        let minute = pattern.find('m')?;
        let period = pattern.find(['a', 'b', 'B']).unwrap_or(usize::MAX);
        let mut fields = [
            (hour, TimeField::Hour),
            (minute, TimeField::Minute),
            (period, TimeField::Period),
        ];
        fields.sort_by_key(|(position, _)| *position);
        Some(TimeOrder {
            fields: [fields[0].1, fields[1].1, fields[2].1],
            rtl: self.rtl,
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
        let pattern = winui_pattern(template, self.chinese);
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

fn time_pattern(template: &str, twelve: bool) -> String {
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
                    ("hour.integer" | "hour.numeric", Some("2")) => {
                        if twelve {
                            "hh"
                        } else {
                            "HH"
                        }
                    }
                    ("hour.integer" | "hour.numeric", _) => {
                        if twelve {
                            "h"
                        } else {
                            "H"
                        }
                    }
                    ("minute.integer" | "minute.numeric", Some("2")) => "mm",
                    ("minute.integer" | "minute.numeric", _) => "m",
                    ("second.integer" | "second.numeric", Some("2")) => "ss",
                    ("second.integer" | "second.numeric", _) => "s",
                    ("period.abbreviated" | "period.full" | "period.short", _) => "a",
                    _ => "",
                };
                pattern.push_str(token);
            }
        }
    }
    pattern
}

fn winui_pattern(template: &str, chinese: bool) -> String {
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
                    // Windows/WinUI formats the Chinese full month numerically
                    // ("12月"), matching the fallback; Apple's wide standalone
                    // Chinese month would otherwise be "十二月".
                    ("month.full", _) if chinese => "LLL",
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
