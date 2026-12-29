//! Native date formatting and calendar arithmetic for date controls.
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike};
#[cfg(test)]
mod tests;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::Native;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos::Native;

/// The preferred locale. Tags use BCP 47, e.g. `fr-FR`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalendarLanguage {
    #[default]
    English,
    Chinese,
    System,
    Tag(&'static str),
}
impl CalendarLanguage {
    pub fn tag(self) -> Option<&'static str> {
        match self {
            Self::English => Some("en-US"),
            Self::Chinese => Some("zh-CN"),
            Self::System => None,
            Self::Tag(tag) => Some(tag),
        }
    }
}
/// The clock a time picker displays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClockIdentifier {
    /// Follow the locale's default clock.
    #[default]
    System,
    TwelveHour,
    TwentyFourHour,
}
/// One field of a localized date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateField {
    Day,
    Month,
    Year,
}
/// The field order and direction WinUI uses for the date picker's columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateOrder {
    pub fields: [DateField; 3],
    pub rtl: bool,
}
/// One field of a localized time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeField {
    Hour,
    Minute,
    Period,
}
/// The field order and direction WinUI uses for the time picker's columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeOrder {
    pub fields: [TimeField; 3],
    pub rtl: bool,
}
/// The display calendar. Public date values stay Gregorian.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalendarIdentifier {
    #[default]
    Gregorian,
    Thai,
    Hebrew,
    Hijri,
    Persian,
    UmAlQura,
}
#[derive(Debug)]
pub struct Parts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub title: String,
    pub year_label: String,
    pub month_label: String,
    pub day_label: String,
}
/// A snapshot of the requested locale, reusable on the UI thread.
pub struct Calendar {
    native: Option<Native>,
    language: CalendarLanguage,
    twelve_hour: bool,
    id: CalendarIdentifier,
    cache: RefCell<HashMap<NaiveDate, (Rc<Parts>, bool)>>,
    formatted: RefCell<HashMap<(NaiveDate, String), String>>,
    formatted_time: RefCell<HashMap<(NaiveTime, String, bool), String>>,
}
impl Calendar {
    pub fn new(language: CalendarLanguage, id: CalendarIdentifier) -> Self {
        Self::for_locale(language.tag(), id)
    }
    pub fn for_locale(tag: Option<&str>, id: CalendarIdentifier) -> Self {
        let native = Native::new(tag, id).or_else(|| Native::new(None, id));
        let language = if tag.is_some_and(|s| s.starts_with("zh")) {
            CalendarLanguage::Chinese
        } else {
            CalendarLanguage::English
        };
        let twelve_hour = native.as_ref().map_or(
            !tag.is_some_and(|s| s.starts_with("zh") || s.starts_with("ja") || s.starts_with("ko")),
            Native::default_twelve_hour,
        );
        Self {
            native,
            language,
            twelve_hour,
            id,
            cache: RefCell::default(),
            formatted: RefCell::default(),
            formatted_time: RefCell::default(),
        }
    }
    /// Week start indexed from Sunday (0) through Saturday (6).
    pub fn first_weekday(&self) -> u32 {
        self.native.as_ref().map_or(0, Native::first_weekday) % 7
    }
    /// Whether a clock identifier resolves to a 12-hour clock in this locale.
    pub fn clock_is_twelve_hour(&self, clock: ClockIdentifier) -> bool {
        match clock {
            ClockIdentifier::TwelveHour => true,
            ClockIdentifier::TwentyFourHour => false,
            ClockIdentifier::System => self.twelve_hour,
        }
    }
    /// The localized order of the date picker's day, month and year columns.
    pub fn date_order(&self) -> DateOrder {
        self.native
            .as_ref()
            .and_then(Native::date_order)
            .unwrap_or_else(|| {
                let fields = if self.language == CalendarLanguage::Chinese {
                    [DateField::Year, DateField::Month, DateField::Day]
                } else {
                    [DateField::Month, DateField::Day, DateField::Year]
                };
                DateOrder { fields, rtl: false }
            })
    }
    /// The localized order of the time picker's hour, minute and period columns.
    pub fn time_order(&self, clock: ClockIdentifier) -> TimeOrder {
        let twelve = self.clock_is_twelve_hour(clock);
        self.native
            .as_ref()
            .and_then(|n| n.time_order(twelve))
            .unwrap_or_else(|| {
                fallback_time_order(self.language == CalendarLanguage::Chinese, twelve)
            })
    }
    /// Format a time with a WinUI time template such as `"{hour.integer(1)}"`.
    /// Empty templates use the locale's short time pattern.
    pub fn format_time(
        &self,
        time: NaiveTime,
        template: Option<&str>,
        clock: ClockIdentifier,
    ) -> String {
        let twelve = self.clock_is_twelve_hour(clock);
        let template = template.filter(|t| !t.is_empty()).unwrap_or("shorttime");
        let key = (time, template.to_owned(), twelve);
        if let Some(text) = self.formatted_time.borrow().get(&key) {
            return text.clone();
        }
        let text = self
            .native
            .as_ref()
            .and_then(|n| n.format_time(time, template, twelve))
            .unwrap_or_else(|| {
                fallback_time(
                    time,
                    template,
                    twelve,
                    self.language == CalendarLanguage::Chinese,
                )
            });
        let mut cache = self.formatted_time.borrow_mut();
        if cache.len() >= 1024 {
            cache.clear();
        }
        cache.insert(key, text.clone());
        text
    }
    /// Short weekday headers in display order.
    pub fn weekdays(&self) -> [String; 7] {
        let mut labels = self
            .native
            .as_ref()
            .map(Native::weekdays)
            .unwrap_or_else(|| {
                if self.language == CalendarLanguage::Chinese {
                    ["日", "一", "二", "三", "四", "五", "六"]
                } else {
                    ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"]
                }
                .map(String::from)
            });
        labels.rotate_left(self.first_weekday() as usize);
        labels
    }
    /// Use the legacy Gregorian (or Thai solar) representation when the OS
    /// cannot represent this date in the requested calendar.
    pub fn parts(&self, d: NaiveDate) -> Rc<Parts> {
        self.resolve(d).0
    }
    pub(crate) fn is_native(&self, d: NaiveDate) -> bool {
        self.resolve(d).1
    }
    fn resolve(&self, d: NaiveDate) -> (Rc<Parts>, bool) {
        if let Some(entry) = self.cache.borrow().get(&d) {
            return entry.clone();
        }
        let native = self.native.as_ref().and_then(|n| n.parts(d));
        let supported = native.is_some();
        let p = Rc::new(native.unwrap_or_else(|| {
            let year = d.year()
                + if self.id == CalendarIdentifier::Thai {
                    543
                } else {
                    0
                };
            let month = d.month();
            let day = d.day();
            let zh = self.language == CalendarLanguage::Chinese;
            Parts {
                year,
                month,
                day,
                title: if zh {
                    format!("{year}年{month}月")
                } else {
                    format!("{} {year}", d.format("%B"))
                },
                month_label: if zh {
                    format!("{month}月")
                } else {
                    d.format("%b").to_string()
                },
                day_label: day.to_string(),
                year_label: year.to_string(),
            }
        }));
        let mut cache = self.cache.borrow_mut();
        if cache.len() >= 1024 {
            cache.clear()
        }
        cache.insert(d, (p.clone(), supported));
        (p, supported)
    }
    /// Format a date with the localized short-date pattern, or with a WinUI
    /// `DateTimeFormatter` template such as
    /// `"{dayofweek.full}, {month.full} {day.integer}, {year.full}"`.
    /// Empty templates use the localized short date.
    pub fn format(&self, d: NaiveDate, template: Option<&str>) -> String {
        let template = template.filter(|t| !t.is_empty());
        let key = (d, template.unwrap_or_default().to_owned());
        if let Some(text) = self.formatted.borrow().get(&key) {
            return text.clone();
        }
        let native_template = match template {
            Some("day") => Some("{day.integer}"),
            other => other,
        };
        let text = self
            .native
            .as_ref()
            .and_then(|n| n.format(d, native_template))
            .unwrap_or_else(|| self.fallback_format(d, template));
        let mut cache = self.formatted.borrow_mut();
        if cache.len() >= 1024 {
            cache.clear();
        }
        cache.insert(key, text.clone());
        text
    }
    fn fallback_format(&self, d: NaiveDate, template: Option<&str>) -> String {
        let zh = self.language == CalendarLanguage::Chinese;
        let Some(template) = template else {
            return if zh {
                format!("{:04}/{:02}/{:02}", d.year(), d.month(), d.day())
            } else {
                format!("{:02}/{:02}/{:04}", d.month(), d.day(), d.year())
            };
        };
        let parts = self.parts(d);
        if template == "day" {
            return parts.day.to_string();
        }
        let mut out = String::new();
        for part in parse_template(template) {
            match part {
                FormatPart::Literal(text) => out.push_str(text),
                FormatPart::Token { name, arg } => {
                    out.push_str(&fallback_token(self, d, &parts, name, arg, zh))
                }
            }
        }
        out
    }
    // Count Hebrew leap months before this year. Align each 4-column
    // viewport to the same continuous sequence, even in 13-month years.
    pub(crate) fn year_row_origin(&self, d: NaiveDate) -> i32 {
        let year = self.parts(d).year;
        let leap = if self.id == CalendarIdentifier::Hebrew && year > 0 && self.is_native(d) {
            (7 * year - 6).div_euclid(19)
        } else {
            0
        };
        (year - 1) * 12 + leap
    }
    /// First civil date of the containing month.
    pub fn month_start(&self, d: NaiveDate) -> NaiveDate {
        d.checked_sub_signed(Duration::days(i64::from(self.parts(d).day) - 1))
            .unwrap_or(NaiveDate::MIN)
    }
    fn next(&self, d: NaiveDate) -> NaiveDate {
        // A 32-day probe lands in the following month for the supported calendars.
        let next = self.month_start(d + Duration::days(32));
        if next > d {
            next
        } else {
            d + Duration::days(1)
        }
    }
    pub(crate) fn shift_months(&self, d: NaiveDate, n: i32) -> NaiveDate {
        let mut start = self.month_start(d);
        let delta = d - start;
        for _ in 0..n.unsigned_abs() {
            start = if n < 0 {
                self.month_start(start - Duration::days(1))
            } else {
                self.next(start)
            }
        }
        (start + delta).min(self.next(start) - Duration::days(1))
    }
    /// First civil date of the containing year.
    pub fn year_start(&self, d: NaiveDate) -> NaiveDate {
        let mut start = self.month_start(d);
        let year = self.parts(d).year;
        for _ in 0..13 {
            let Some(prev) = start.pred_opt() else { break };
            if self.parts(prev).year != year {
                break;
            }
            start = self.month_start(prev)
        }
        start
    }
    pub(crate) fn shift_years(&self, d: NaiveDate, n: i32) -> NaiveDate {
        if n == 0 {
            return d;
        }
        let mut start = self.year_start(d);
        let mut target = start;
        for _ in 0..n.unsigned_abs() {
            target = if n < 0 {
                self.year_start(target - Duration::days(1))
            } else {
                let probe = target + Duration::days(390);
                if self.is_native(probe) == self.is_native(target) {
                    self.year_start(probe)
                } else {
                    // A partial year at a calendar boundary can be shorter
                    // than the probe. Find the first day outside this year.
                    let mut last = target;
                    let mut next = probe;
                    while (next - last).num_days() > 1 {
                        let mid = last + Duration::days((next - last).num_days() / 2);
                        if self.is_native(mid) == self.is_native(target)
                            && self.parts(mid).year == self.parts(target).year
                        {
                            last = mid;
                        } else {
                            next = mid;
                        }
                    }
                    next
                }
            }
        }
        if self.is_native(target) != self.is_native(d) {
            return target;
        }
        let year = self.parts(target).year;
        let source = self.month_start(d);
        let mut ordinal = 0;
        while start < source && ordinal < 12 {
            start = self.next(start);
            ordinal += 1;
        }
        // Adar I is inserted before Adar in a Hebrew leap year. Keep Nisan
        // and later months aligned when jumping across leap years.
        if self.id == CalendarIdentifier::Hebrew && ordinal >= 5 {
            let leap = |y: i32| (7 * y + 1).rem_euclid(19) < 7;
            match (leap(self.parts(d).year), leap(year)) {
                (true, false) if ordinal > 5 => ordinal -= 1,
                (false, true) => ordinal += 1,
                _ => {}
            }
        }
        for _ in 0..ordinal {
            let next = self.next(target);
            if self.parts(next).year != year {
                break;
            }
            target = next;
        }
        self.with_day(target, self.parts(d).day)
    }
    pub(crate) fn with_day(&self, d: NaiveDate, day: u32) -> NaiveDate {
        let start = self.month_start(d);
        (start + Duration::days(i64::from(day.max(1)) - 1))
            .min(self.next(start) - Duration::days(1))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FormatPart<'a> {
    Literal(&'a str),
    Token { name: &'a str, arg: Option<&'a str> },
}

/// Split a WinUI `DateTimeFormatter` template into literal runs and tokens.
pub(crate) fn parse_template(template: &str) -> Vec<FormatPart<'_>> {
    let mut parts = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        if open > 0 {
            parts.push(FormatPart::Literal(&rest[..open]));
        }
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            parts.push(FormatPart::Literal(&rest[open..]));
            return parts;
        };
        let raw = &after[..close];
        let (name, arg) = match raw.split_once('(') {
            Some((name, arg)) => (name, arg.strip_suffix(')')),
            None => (raw, None),
        };
        parts.push(FormatPart::Token { name, arg });
        rest = &after[close + 1..];
    }
    if !rest.is_empty() {
        parts.push(FormatPart::Literal(rest));
    }
    parts
}

fn fallback_time_order(zh: bool, twelve: bool) -> TimeOrder {
    let fields = if twelve && zh {
        [TimeField::Period, TimeField::Hour, TimeField::Minute]
    } else {
        [TimeField::Hour, TimeField::Minute, TimeField::Period]
    };
    TimeOrder { fields, rtl: false }
}

fn fallback_time(time: NaiveTime, template: &str, twelve: bool, zh: bool) -> String {
    let period = if time.hour() < 12 {
        if zh { "上午" } else { "AM" }
    } else if zh {
        "下午"
    } else {
        "PM"
    };
    let hour12 = match time.hour() % 12 {
        0 => 12,
        h => h,
    };
    let short = match (twelve, zh) {
        (true, true) => format!("{period} {hour12}:{:02}", time.minute()),
        (true, false) => format!("{hour12}:{:02} {period}", time.minute()),
        (false, _) => format!("{:02}:{:02}", time.hour(), time.minute()),
    };
    if template == "shorttime" {
        return short;
    }
    let mut out = String::new();
    for part in parse_template(template) {
        match part {
            FormatPart::Literal(text) => out.push_str(text),
            FormatPart::Token { name, arg } => {
                let value = match name {
                    "hour.integer" | "hour.numeric" => {
                        let h = if twelve { hour12 } else { time.hour() };
                        if arg == Some("2") {
                            format!("{h:02}")
                        } else {
                            h.to_string()
                        }
                    }
                    "minute.integer" | "minute.numeric" => {
                        if arg == Some("2") {
                            format!("{:02}", time.minute())
                        } else {
                            time.minute().to_string()
                        }
                    }
                    "second.integer" | "second.numeric" => {
                        if arg == Some("2") {
                            format!("{:02}", time.second())
                        } else {
                            time.second().to_string()
                        }
                    }
                    "period.abbreviated" | "period.full" | "period.short" => period.to_owned(),
                    _ => String::new(),
                };
                out.push_str(&value);
            }
        }
    }
    out
}

fn fallback_token(
    cal: &Calendar,
    d: NaiveDate,
    parts: &Parts,
    name: &str,
    arg: Option<&str>,
    zh: bool,
) -> String {
    let padded = |value: u32, width: usize| match arg {
        Some(arg) if arg.parse::<usize>().ok() == Some(width) => format!("{value:0width$}"),
        _ => value.to_string(),
    };
    match name {
        "year.full" => parts.year.to_string(),
        "year.abbreviated" => format!("{:02}", parts.year.rem_euclid(100)),
        "month.full" => {
            if zh {
                format!("{}月", parts.month)
            } else if cal.id == CalendarIdentifier::Gregorian {
                d.format("%B").to_string()
            } else {
                parts.month_label.clone()
            }
        }
        "month.abbreviated" => {
            if zh {
                format!("{}月", parts.month)
            } else if cal.id == CalendarIdentifier::Gregorian {
                d.format("%b").to_string()
            } else {
                parts.month_label.clone()
            }
        }
        "month.integer" | "month.numeric" => padded(parts.month, 2),
        "day.integer" | "day.numeric" | "day" => padded(parts.day, 2),
        "dayofweek.full" => {
            let index = d.weekday().num_days_from_sunday() as usize;
            if zh {
                [
                    "星期日",
                    "星期一",
                    "星期二",
                    "星期三",
                    "星期四",
                    "星期五",
                    "星期六",
                ][index]
                    .to_owned()
            } else {
                d.format("%A").to_string()
            }
        }
        "dayofweek.abbreviated" => {
            let index = d.weekday().num_days_from_sunday() as usize;
            if arg == Some("2") {
                cal.weekdays()[index].clone()
            } else if zh {
                ["周日", "周一", "周二", "周三", "周四", "周五", "周六"][index].to_owned()
            } else {
                d.format("%a").to_string()
            }
        }
        "era.full" => {
            if zh {
                "公元".to_owned()
            } else {
                "Anno Domini".to_owned()
            }
        }
        "era.abbreviated" => {
            if zh {
                "公元".to_owned()
            } else {
                "AD".to_owned()
            }
        }
        _ => String::new(),
    }
}
