//! Inline calendar with controlled, potentially disjoint selection.
use super::{ButtonAppearance, CLEAR, fluent_icon_button, interaction};
use crate::{
    FluentTheme,
    icons::{IconStyle, icon_variant},
};
pub use chrono::NaiveDate as CalendarDate;
use chrono::{Datelike, Days, Local, Months};
use nsh_core::{
    KeyCapture,
    element::{ElementRef, Painter, canvas},
    keymap::{Key, Keystroke, Modifiers},
    prelude::*,
};
#[cfg(test)]
mod tests;
use std::rc::Rc;

/// How activating a day changes the proposed selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalendarSelectionMode {
    None,
    #[default]
    Single,
    Multiple,
}
/// Language of month names and weekday headings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalendarLanguage {
    #[default]
    English,
    Chinese,
}
/// Solar year numbering. Values and callbacks always use Gregorian dates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalendarIdentifier {
    #[default]
    Gregorian,
    Thai,
}
impl CalendarIdentifier {
    fn offset(self) -> i32 {
        if self == Self::Thai { 543 } else { 0 }
    }
}
/// Calendar options. The date anchors are read once on construction.
#[derive(Clone, Copy)]
pub struct CalendarViewSettings {
    pub today: CalendarDate,
    pub display_date: Option<CalendarDate>,
    pub selection_mode: Prop<CalendarSelectionMode>,
    pub group_labels: Prop<bool>,
    /// Dim dates belonging to the previous or next month.
    pub out_of_scope: Prop<bool>,
    pub language: Prop<CalendarLanguage>,
    pub identifier: Prop<CalendarIdentifier>,
    pub disabled: Prop<bool>,
}
impl Default for CalendarViewSettings {
    fn default() -> Self {
        Self {
            today: Local::now().date_naive(),
            display_date: None,
            selection_mode: CalendarSelectionMode::Single.into(),
            group_labels: true.into(),
            out_of_scope: true.into(),
            language: CalendarLanguage::English.into(),
            identifier: CalendarIdentifier::Gregorian.into(),
            disabled: false.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mode {
    Month,
    Year,
    Decade,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Page {
    date: CalendarDate,
    mode: Mode,
}
fn date(year: i32, month: u32) -> CalendarDate {
    CalendarDate::from_ymd_opt(year, month, 1).unwrap()
}
fn bounded(d: CalendarDate) -> CalendarDate {
    d.clamp(date(1, 1), date(10000, 1).pred_opt().unwrap())
}
fn shift(d: CalendarDate, n: i32) -> CalendarDate {
    let months = Months::new(n.unsigned_abs());
    bounded(
        if n < 0 {
            d.checked_sub_months(months)
        } else {
            d.checked_add_months(months)
        }
        .unwrap_or(d),
    )
}
impl Page {
    fn decade(self, offset: i32) -> i32 {
        (self.date.year() + offset) / 10 * 10 - offset
    }
    fn item(self, index: i32, offset: i32) -> CalendarDate {
        let d = self.date;
        match self.mode {
            Mode::Month => {
                let start = d.with_day(1).unwrap();
                start - Days::new(start.weekday().num_days_from_sunday().into())
                    + chrono::Duration::days(index.into())
            }
            Mode::Year => date(
                d.year() + index.div_euclid(12),
                index.rem_euclid(12) as u32 + 1,
            ),
            Mode::Decade => {
                // Four columns stay aligned when successive decades share a row.
                let first = self.decade(offset);
                date(first - (first + offset - 2).rem_euclid(4) + index, 1)
            }
        }
    }
    fn row_height(self) -> f32 {
        if self.mode == Mode::Month { 40. } else { 70. }
    }
    fn rows_to(self, next: Self, offset: i32) -> i32 {
        if self.mode != next.mode {
            return 0;
        }
        let first = self.item(0, offset);
        let target = next.item(0, offset);
        match self.mode {
            Mode::Month => (target - first).num_weeks() as i32,
            Mode::Year => (target.year() - first.year()) * 3,
            Mode::Decade => (target.year() - first.year()) / 4,
        }
    }
    fn step(self, n: i32) -> Self {
        let months = match self.mode {
            Mode::Month => 1,
            Mode::Year => 12,
            Mode::Decade => 120,
        };
        Self {
            date: shift(self.date, n * months),
            ..self
        }
    }
    fn up(self) -> Self {
        Self {
            mode: match self.mode {
                Mode::Month => Mode::Year,
                _ => Mode::Decade,
            },
            ..self
        }
    }
    fn down(self, d: CalendarDate) -> Self {
        match self.mode {
            Mode::Decade => Self {
                date: shift(self.date, (d.year() - self.date.year()) * 12),
                mode: Mode::Year,
            },
            Mode::Year => Self {
                date: shift(
                    self.date,
                    (d.year() - self.date.year()) * 12 + d.month() as i32
                        - self.date.month() as i32,
                ),
                mode: Mode::Month,
            },
            Mode::Month => Self { date: d, ..self },
        }
    }
    fn matches(self, d: CalendarDate) -> bool {
        match self.mode {
            Mode::Month => self.date == d,
            Mode::Year => self.date.year() == d.year() && self.date.month() == d.month(),
            Mode::Decade => self.date.year() == d.year(),
        }
    }
    fn title(self, lang: CalendarLanguage, offset: i32) -> String {
        let year = self.date.year() + offset;
        match self.mode {
            Mode::Month if lang == CalendarLanguage::English => {
                format!("{} {year}", self.date.format("%B"))
            }
            Mode::Month => format!("{year}年{}月", self.date.month()),
            Mode::Year => year.to_string(),
            Mode::Decade => {
                let first = self.decade(offset) + offset;
                format!("{first} - {}", first + 9)
            }
        }
    }
}
fn proposal(
    mode: CalendarSelectionMode,
    mut selected: Vec<CalendarDate>,
    d: CalendarDate,
) -> Option<Vec<CalendarDate>> {
    if mode == CalendarSelectionMode::None {
        return None;
    }
    let remove = selected.contains(&d);
    if mode == CalendarSelectionMode::Single {
        selected.clear()
    } else {
        selected.retain(|v| *v != d)
    }
    if !remove {
        selected.push(d)
    }
    Some(selected)
}

#[derive(Clone, Copy)]
struct Motion {
    header: AnimatedValue,
    opacity: AnimatedValue,
    scale: AnimatedValue,
    y: AnimatedValue,
    extra: Signal<(i32, i32)>,
    generation: Signal<u64>,
}
const CURVE: Easing = Easing::Bezier(0.4, 0., 0.2, 1.);
fn tracks(old: Page, new: Page, offset: i32, reduced: bool) -> [(f32, f32, f32); 4] {
    let zoom = old.mode != new.mode;
    let scale = if new.mode > old.mode { 1.29 } else { 0.84 };
    let y = old.rows_to(new, offset) as f32 * new.row_height();
    let track = |from, to, ms, enabled: bool| {
        if reduced || !enabled {
            (to, to, 0.)
        } else {
            (from, to, ms)
        }
    };
    [
        track(0., 1., 167., zoom),
        track(0., 1., 350., zoom),
        track(scale, 1., 350., zoom),
        track(y, 0., 300., !zoom),
    ]
}
impl Motion {
    fn new() -> Self {
        Self {
            header: animated_value(1.),
            opacity: animated_value(1.),
            scale: animated_value(1.),
            y: animated_value(0.),
            extra: signal((0, 0)),
            generation: signal(0),
        }
    }
    fn play(self, old: Page, new: Page, offset: i32, reduced: bool) {
        let generation = self.generation.get_untracked().wrapping_add(1);
        self.generation.set(generation);
        let delta = old.rows_to(new, offset);
        let (before, after) = self.extra.get_untracked();
        let union = ((before + delta).max(0), (after - delta).max(0));
        // Bound the number of mounted rows during extended key repeat.
        let resume = before + after > 0 && union.0 + union.1 <= 12;
        self.extra.set(if reduced || delta == 0 {
            (0, 0)
        } else if resume {
            union
        } else {
            (delta.max(0), (-delta).max(0))
        });
        for (value, (from, to, ms)) in [self.header, self.opacity, self.scale, self.y]
            .into_iter()
            .zip(tracks(old, new, offset, reduced))
        {
            value.stop();
            if ms == 0. {
                value.set(to)
            } else {
                if value == self.y && resume {
                    // Rebase on the compositor's live position, including a
                    // reversal between two frames. No async readback needed.
                    value.set_offset(from);
                    value.flatten_offset();
                } else {
                    value.set(from);
                }
                let end = value.timing(to, ms, CURVE);
                if value == self.y {
                    spawn(async move {
                        if end.await && self.generation.get_untracked() == generation {
                            self.extra.set((0, 0))
                        }
                    });
                }
            }
        }
    }
}
struct Calendar {
    theme: FluentTheme,
    settings: CalendarViewSettings,
    page: Signal<Page>,
    selected: Prop<Vec<CalendarDate>>,
    change: Box<dyn Fn(Vec<CalendarDate>)>,
    motion: Motion,
    grid_node: ElementRef,
}
impl Calendar {
    fn navigate(&self, next: Page) {
        let old = self.page.get_untracked();
        if old == next || self.settings.disabled.get_untracked() {
            return;
        }
        self.page.set(next);
        let offset = self.settings.identifier.get_untracked().offset();
        if old.mode != next.mode || old.item(0, offset) != next.item(0, offset) {
            self.motion
                .play(old, next, offset, self.theme.reduced_motion())
        }
    }
    fn activate(&self, d: CalendarDate) {
        if self.settings.disabled.get_untracked() || bounded(d) != d {
            return;
        }
        let page = self.page.get_untracked();
        self.navigate(page.down(d));
        if page.mode == Mode::Month
            && let Some(values) = proposal(
                self.settings.selection_mode.get_untracked(),
                self.selected.get_untracked(),
                d,
            )
        {
            (self.change)(values)
        }
    }
    fn key(&self, e: &KeyEvent) {
        let page = self.page.get_untracked();
        if e.modifiers.alt || e.modifiers.cmd {
            return;
        }
        if e.modifiers.ctrl {
            match e.key.as_ref() {
                "ArrowUp" => self.navigate(page.up()),
                "ArrowDown" if page.mode != Mode::Month => self.activate(page.date),
                _ => {}
            }
            return;
        }
        let width = if page.mode == Mode::Month { 7 } else { 4 };
        let n = match e.key.as_ref() {
            "PageUp" => return self.navigate(page.step(-1)),
            "PageDown" => return self.navigate(page.step(1)),
            "ArrowLeft" => -1,
            "ArrowRight" => 1,
            "ArrowUp" => -width,
            "ArrowDown" => width,
            _ if interaction::activation_key(e).is_some() && !e.repeat => {
                return self.activate(page.date);
            }
            _ => return,
        };
        let date = match page.mode {
            Mode::Month => bounded(page.date + chrono::Duration::days(n.into())),
            Mode::Year => shift(page.date, n),
            Mode::Decade => shift(page.date, n * 12),
        };
        self.navigate(Page { date, ..page });
    }
    fn grid(self: &Rc<Self>) -> nsh_core::element::View {
        let page = self.page.get();
        let settings = self.settings;
        let p = self.theme.palette();
        let lang = settings.language.get();
        let offset = settings.identifier.get().offset();
        let days = page.mode == Mode::Month;
        let mut body = view().flex_col().items_center();
        if days {
            let names = match lang {
                CalendarLanguage::English => ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
                CalendarLanguage::Chinese => ["日", "一", "二", "三", "四", "五", "六"],
            };
            body = body.child(view().flex_row().h(px(44.)).children(names.map(|name| {
                view().w(px(40.)).items_center().justify_center().child(
                    text(name)
                        .text_size(px(12.))
                        .font_weight(if lang == CalendarLanguage::English {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(p.ink),
                )
            })));
        }
        let (rows, cols) = if days { (6, 7) } else { (4, 4) };
        // Lay out the union of the two viewports once. Overlapping weeks
        // are the same row, not two copies sliding past each other.
        let (before, after) = self.motion.extra.get();
        let first = -before;
        let h = page.row_height();
        let mut strip = view()
            .absolute()
            .top(px(first as f32 * h))
            .bind_translate_y(&self.motion.y);
        for row in first..rows + after {
            let mut line =
                view()
                    .flex_row()
                    .h(px(h))
                    .flex_shrink_0()
                    .when(!(0..rows).contains(&row), |v| {
                        v.pointer_events(PointerEvents::None)
                            .accessibility_elements_hidden(true)
                    });
            for col in 0..cols {
                let d = page.item(row * cols + col, offset);
                let w = if days { 40. } else { 70. };
                let slot = view().w(px(w)).h(px(h)).items_center().justify_center();
                if d != bounded(d) {
                    line = line.child(slot);
                    continue;
                }
                let month = || {
                    if lang == CalendarLanguage::English {
                        d.format("%b").to_string()
                    } else {
                        format!("{}月", d.month())
                    }
                };
                let label = match page.mode {
                    Mode::Month => d.day().to_string(),
                    Mode::Year => month(),
                    Mode::Decade => (d.year() + offset).to_string(),
                };
                let name = if days { d.to_string() } else { label.clone() };
                let outside = match page.mode {
                    Mode::Month => d.month() != page.date.month(),
                    Mode::Year => d.year() != page.date.year(),
                    Mode::Decade => {
                        !(page.decade(offset)..page.decade(offset) + 10).contains(&d.year())
                    }
                };
                let today = Page {
                    date: settings.today,
                    mode: page.mode,
                }
                .matches(d);
                let selected = self.selected;
                let on = computed(move || {
                    days && settings.selection_mode.get() != CalendarSelectionMode::None
                        && selected.get().contains(&d)
                });
                let this = self.clone();
                let mut cell = view()
                    .size(px(if days { 38. } else { 52. }))
                    .group_named("calendar-cell")
                    .items_center()
                    .justify_center()
                    .rounded(px(if days { 19. } else { 26. }))
                    .border(px(if today { 0. } else { 1. }))
                    .border_color(move || {
                        if !today && on.get() {
                            p.accent_fill
                        } else {
                            CLEAR
                        }
                    })
                    .role(AccessibilityRole::Button)
                    .label(SharedString::from(name))
                    .disabled(settings.disabled)
                    .accessibility_state(move || AccessibilityState {
                        selected: on.get(),
                        ..Default::default()
                    })
                    .bg(move || {
                        if !today || on.get() {
                            CLEAR
                        } else if settings.disabled.get() {
                            p.accent_fill_disabled
                        } else {
                            p.accent_fill
                        }
                    })
                    .hover(move |s| {
                        s.bg(move || {
                            if !today {
                                p.subtle_fill_hover
                            } else if on.get() {
                                CLEAR
                            } else {
                                p.accent_fill_hover
                            }
                        })
                        .border_color(move || {
                            if on.get() && !today {
                                p.accent_fill_hover
                            } else {
                                CLEAR
                            }
                        })
                    })
                    .active(move |s| {
                        s.bg(move || {
                            if !today {
                                p.subtle_fill_pressed
                            } else if on.get() {
                                CLEAR
                            } else {
                                p.accent_fill_pressed
                            }
                        })
                    })
                    .focusable(false)
                    .on_press(move |_: &()| {
                        this.grid_node.focus();
                        this.activate(d)
                    })
                    // Independent layout rounding of nested views shifts their centers
                    // at fractional DPI. Rasterize all three radii in one coordinate space.
                    .when(today && days, |cell| {
                        cell.child(
                            canvas(move || {
                                if !on.get() {
                                    return Painter::new();
                                }
                                let accent = if settings.disabled.get() {
                                    p.accent_fill_disabled
                                } else {
                                    p.accent_fill
                                };
                                let circle = |p: Painter, r: f32| {
                                    p.begin_path().arc(19., 19., r, 0., std::f32::consts::TAU)
                                };
                                let outer =
                                    circle(Painter::new(), 19.).fill_color(color(accent)).fill();
                                let ring = circle(outer, 18.).fill_color(color(p.on_accent)).fill();
                                circle(ring, 16.)
                                    .fill_style_from_view(nsh_core::SvgPaint::CurrentColor)
                                    .fill()
                            })
                            .absolute()
                            .inset_0()
                            .pointer_events(PointerEvents::None)
                            .text_color(move || {
                                if settings.disabled.get() {
                                    p.accent_fill_disabled
                                } else {
                                    p.accent_fill
                                }
                            })
                            .group_hover_named("calendar-cell", move |s| {
                                s.text_color(p.accent_fill_hover)
                            })
                            .group_active_named("calendar-cell", move |s| {
                                s.text_color(p.accent_fill_pressed)
                            }),
                        )
                    })
                    .child(
                        text(SharedString::from(label))
                            .text_size(px(14.))
                            .text_color(move || {
                                if settings.disabled.get() {
                                    p.disabled_text
                                } else if today {
                                    p.on_accent
                                } else if outside && settings.out_of_scope.get() {
                                    p.muted
                                } else {
                                    p.ink
                                }
                            }),
                    );
                // Keep keyboard focus outside the selected item's 1 DIP stroke.
                if page.matches(d) {
                    cell = cell.child(
                        view()
                            .absolute()
                            .inset(px(if today { -1. } else { -2. }))
                            .rounded(px(28.))
                            .border(px(1.))
                            .border_color(CLEAR)
                            .group_focus_visible_named("calendar-grid", move |s| {
                                s.border_color(p.focus)
                            })
                            .group_hover_named("calendar-cell", |s| s.border_color(CLEAR))
                            .pointer_events(PointerEvents::None),
                    );
                }
                if settings.group_labels.get()
                    && ((days && d.day() == 1) || (page.mode == Mode::Year && d.month() == 1))
                {
                    cell = cell.child(
                        text(SharedString::from(if days {
                            month()
                        } else {
                            (d.year() + offset).to_string()
                        }))
                        .absolute()
                        .top(px(if days { 0. } else { 6. }))
                        .text_size(px(8.))
                        .text_color(if today {
                            p.on_accent
                        } else {
                            p.muted
                        }),
                    );
                }
                line = line.child(slot.child(cell));
            }
            strip = strip.child(line);
        }
        body.child(
            view()
                .relative()
                .w(px(280.))
                .h(px(rows as f32 * h))
                .overflow_hidden()
                .child(strip),
        )
    }
}

/// Build an inline calendar. Navigation is local, selection is caller-owned.
/// ```no_run
/// use fluent_nsh::controls::*;
/// use nsh_core::prelude::*;
/// let days = signal(Vec::<CalendarDate>::new());
/// let calendar = fluent_calendar_view(days, CalendarViewSettings::default(), move |v| days.set(v));
/// ```
pub fn fluent_calendar_view(
    selected: impl Into<Prop<Vec<CalendarDate>>>,
    settings: CalendarViewSettings,
    change: impl Fn(Vec<CalendarDate>) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette();
    let motion = Motion::new();
    let page = signal(Page {
        date: bounded(settings.display_date.unwrap_or(settings.today)),
        mode: Mode::Month,
    });
    let calendar = Rc::new(Calendar {
        theme,
        settings,
        page,
        selected: selected.into(),
        change: Box::new(change),
        motion,
        grid_node: element_ref(),
    });
    let title = computed(move || {
        SharedString::from(
            page.get()
                .title(settings.language.get(), settings.identifier.get().offset()),
        )
    });
    let heading = calendar.clone();
    let mut header = view()
        .flex_row()
        .items_center()
        .h(px(48.))
        .px(px(7.))
        .gap(px(6.))
        .border_b(px(1.))
        .border_color(p.border)
        .child(
            fluent_icon_button(
                title,
                ButtonAppearance::Subtle,
                computed(move || settings.disabled.get() || page.get().mode == Mode::Decade),
                move || heading.navigate(page.get_untracked().up()),
                view()
                    .pl(px(8.))
                    .bind_opacity(&motion.header)
                    .child(dynamic(move || {
                        let title = title.get();
                        let heading = text("")
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD);
                        if let Some((year, month)) =
                            title.strip_suffix('月').and_then(|s| s.split_once('年'))
                        {
                            heading
                                .child(year.to_owned())
                                .child(text("年").font_weight(FontWeight::NORMAL))
                                .child(month.to_owned())
                                .child(text("月").font_weight(FontWeight::NORMAL))
                        } else {
                            heading.child(title.to_string())
                        }
                    })),
            )
            .flex_row()
            .justify_start()
            .flex_1(),
        );
    for (n, name, glyph) in [(-1, "Previous", "caret_up"), (1, "Next", "caret_down")] {
        let markup = icon_variant(glyph, 12, IconStyle::Filled, None)
            .expect("bundled calendar caret")
            .svg_markup()
            .expect("valid caret SVG");
        let c = calendar.clone();
        header = header.child(
            fluent_icon_button(
                name,
                ButtonAppearance::Subtle,
                computed(move || {
                    settings.disabled.get() || {
                        let current = page.get();
                        let offset = settings.identifier.get().offset();
                        current.step(n).item(0, offset) == current.item(0, offset)
                    }
                }),
                move || c.navigate(page.get_untracked().step(n)),
                svg(nsh_core::element::ImageSrc::svg_markup(&markup))
                    .size(px(16.))
                    .text_color(p.ink),
            )
            .w(px(32.))
            .h(px(34.)),
        );
    }
    let keys = calendar.clone();
    let capture = interaction::button_activation_keys()
        .chain(
            [
                Key::Left,
                Key::Right,
                Key::Up,
                Key::Down,
                Key::PageUp,
                Key::PageDown,
            ]
            .map(|key| Keystroke {
                key,
                modifiers: Modifiers::default(),
            }),
        )
        .chain([Key::Up, Key::Down].map(|key| Keystroke {
            key,
            modifiers: Modifiers {
                ctrl: true,
                ..Default::default()
            },
        }));
    let grid = view()
        .element_ref(&calendar.grid_node)
        .capture_keys(KeyCapture::keys(capture))
        .h(px(284.))
        .overflow_hidden()
        .focusable(move || !settings.disabled.get())
        .disabled(settings.disabled)
        .group_named("calendar-grid")
        .on_key_down(move |e: &KeyEvent| keys.key(e))
        .child(
            view()
                .bind_scale(&motion.scale)
                .bind_opacity(&motion.opacity)
                .child(dynamic(move || calendar.grid())),
        );
    view()
        .flex_col()
        .w(px(286.))
        .flex_shrink(0.)
        .rounded(px(4.))
        .border(px(1.))
        .border_color(p.border)
        .bg(p.surface)
        .child(header)
        .child(grid)
}
