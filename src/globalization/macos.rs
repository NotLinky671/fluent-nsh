use super::{CalendarIdentifier, Parts};
use chrono::NaiveDate;
use nsh_platform_macos::objc2::rc::Retained;
use objc2_foundation::{
    NSCalendar, NSCalendarIdentifierBuddhist, NSCalendarIdentifierGregorian,
    NSCalendarIdentifierHebrew, NSCalendarIdentifierIslamic, NSCalendarIdentifierIslamicUmmAlQura,
    NSCalendarIdentifierPersian, NSCalendarUnit, NSDate, NSDateFormatter, NSLocale, NSString,
    NSTimeZone, ns_string,
};

pub(super) struct Native {
    calendar: Retained<NSCalendar>,
    title: Retained<NSDateFormatter>,
    year: Retained<NSDateFormatter>,
    month: Retained<NSDateFormatter>,
    day: Retained<NSDateFormatter>,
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
            title,
            year,
            month,
            day,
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

    pub(super) fn first_weekday(&self) -> u32 {
        // Foundation numbers Sunday through Saturday from 1 to 7.
        self.calendar.firstWeekday() as u32 - 1
    }

    pub(super) fn weekdays(&self) -> [String; 7] {
        self.weekdays.clone()
    }
}
