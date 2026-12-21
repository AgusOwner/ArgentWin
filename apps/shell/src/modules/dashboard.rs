//! The drawer at the top of the screen: who is signed in and for how long,
//! the weather, a large clock, the month, the performance meters and what is
//! playing, all in one view. Clicking the weather card opens the full forecast.
//!
//! ```text
//! ┌─────────────────────────────┬───────────┬─────────┐
//! │ user · uptime               │  weather  │         │
//! ├────────┬────────────────────┼───────────┤  media  │
//! │ clock  │    calendar        │  meters   │         │
//! ├──────────────────────────────────────────────────┤
//! │ shelf: files kept at hand                        │
//! └──────────────────────────────────────────────────┘
//! ```

use crate::{
    actions::Action,
    icons,
    media::Control,
    render::paint::TextStyle,
    state::{self, format_date},
    strings::{text, word},
    ui::{Ctx, Ui},
};
use norbanner_core::{calendar, geom::Rect};
use std::{
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Dashboard,
    /// The full forecast, opened from the summary or the bar's weather item.
    Weather,
}

impl Page {
    fn index(self) -> usize {
        match self {
            Self::Dashboard => 0,
            Self::Weather => 1,
        }
    }
}

/// Shared dashboard geometry and motion. Values are logical pixels before
/// the dashboard density scale is applied.
mod theme {
    pub const TILE_ALPHA: f32 = 0.42;
    pub const PAGE_SLIDE_SECONDS: f32 = 0.28;
    pub const CALENDAR_SLIDE_SECONDS: f32 = 0.26;
    pub const UPTIME_REFRESH: std::time::Duration = std::time::Duration::from_secs(60);
    pub const PROFILE_AVATAR_HEIGHT: f32 = 52.0;
    pub const CALENDAR_WEEKDAY_WIDTH: f32 = 0.72;
    pub const CALENDAR_MUTED_ALPHA: f32 = 0.46;
    pub const CALENDAR_MONTH_HEADER_EM: f32 = 2.0;
    pub const CALENDAR_BUTTON_EM: f32 = 0.9;
    pub const CALENDAR_WEEKDAY_ROW_EM: f32 = 0.8;
    pub const CALENDAR_ROWS: f32 = 6.0;
    pub const TODAY_MARKER_DIAMETER: f32 = 0.92;
    // Caelestia's DefaultSpatial animation token is 500 ms with the
    // expressiveDefaultSpatial cubic-bezier (0.38, 1.21, 0.22, 1).
    pub const PERFORMANCE_TWEEN_SECONDS: f32 = 0.5;
    pub const PERFORMANCE_MEMORY_WARNING: f32 = 0.85;
    pub const PERFORMANCE_STORAGE_WARNING: f32 = 0.9;
}

#[derive(Default)]
pub struct DashState {
    /// Months away from the current one the calendar shows.
    pub month_offset: i32,
    /// The view shown in the dashboard.
    pub page: Page,
    previous_page: Option<Page>,
    page_changed: Option<Instant>,
    calendar_offset_seen: std::cell::Cell<i32>,
    calendar_changed: std::cell::Cell<Option<Instant>>,
    calendar_direction: std::cell::Cell<f32>,
    performance_tween: std::cell::Cell<PerformanceTween>,
}

#[derive(Clone, Copy, Debug, Default)]
struct PerformanceTween {
    from: [Option<f32>; 3],
    target: [Option<f32>; 3],
    started: Option<Instant>,
}

impl PerformanceTween {
    fn values(self, now: Instant) -> [Option<f32>; 3] {
        let Some(started) = self.started else {
            return self.target;
        };
        let progress = (now.saturating_duration_since(started).as_secs_f32()
            / theme::PERFORMANCE_TWEEN_SECONDS)
            .clamp(0.0, 1.0);
        let eased = expressive_default_spatial(progress);
        std::array::from_fn(|i| match (self.from[i], self.target[i]) {
            (Some(from), Some(target)) => Some(from + (target - from) * eased),
            (None, Some(target)) => Some(target * eased),
            (Some(from), None) => Some(from * (1.0 - eased)),
            (None, None) => None,
        })
    }

    fn animating(self, now: Instant) -> bool {
        self.started.is_some_and(|started| {
            now.saturating_duration_since(started)
                < Duration::from_secs_f32(theme::PERFORMANCE_TWEEN_SECONDS)
        })
    }
}

fn expressive_default_spatial(progress: f32) -> f32 {
    fn cubic(t: f32, p1: f32, p2: f32) -> f32 {
        let inverse = 1.0 - t;
        3.0 * inverse * inverse * t * p1 + 3.0 * inverse * t * t * p2 + t * t * t
    }

    // Invert the curve's x component before evaluating y, as CSS/QML's
    // cubic-bezier timing function does.
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..16 {
        let middle = (low + high) * 0.5;
        if cubic(middle, 0.38, 0.22) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }
    cubic((low + high) * 0.5, 1.21, 1.0)
}

impl DashState {
    pub fn select(&mut self, page: Page, now: Instant) {
        if page == self.page {
            return;
        }
        self.previous_page = Some(self.page);
        self.page = page;
        self.page_changed = Some(now);
    }

    pub fn animating(&self, now: Instant) -> bool {
        let page = self.page_changed.is_some_and(|changed| {
            now.saturating_duration_since(changed)
                < std::time::Duration::from_secs_f32(theme::PAGE_SLIDE_SECONDS)
        });
        let (progress, _) = self.calendar_transition(now);
        let performance = self.performance_tween.get().animating(now);
        page || progress < 1.0 || performance
    }

    fn performance_values(&self, target: [Option<f32>; 3], now: Instant) -> [Option<f32>; 3] {
        let mut tween = self.performance_tween.get();
        if tween.target != target {
            let current = tween.values(now);
            tween = PerformanceTween {
                from: current,
                target,
                started: Some(now),
            };
            self.performance_tween.set(tween);
        }
        tween.values(now)
    }

    fn transition(&self, now: Instant) -> (f32, f32) {
        let Some(changed) = self.page_changed else {
            return (1.0, 0.0);
        };
        let elapsed = now.saturating_duration_since(changed).as_secs_f32();
        let progress = (elapsed / theme::PAGE_SLIDE_SECONDS).clamp(0.0, 1.0);
        // Material's emphasized deceleration, approximated with a smooth
        // cubic curve for this renderer's frame-by-frame animation model.
        let eased = 1.0 - (1.0 - progress).powi(3);
        let from = self.previous_page.unwrap_or(self.page).index() as i32;
        let direction = (self.page.index() as i32 - from).signum() as f32;
        (eased, direction)
    }

    fn calendar_transition(&self, now: Instant) -> (f32, f32) {
        let previous = self.calendar_offset_seen.get();
        if previous != self.month_offset {
            self.calendar_offset_seen.set(self.month_offset);
            self.calendar_direction
                .set((self.month_offset - previous).signum() as f32);
            self.calendar_changed.set(Some(now));
        }
        let Some(changed) = self.calendar_changed.get() else {
            return (1.0, 0.0);
        };
        let progress = (now.saturating_duration_since(changed).as_secs_f32()
            / theme::CALENDAR_SLIDE_SECONDS)
            .clamp(0.0, 1.0);
        (
            1.0 - (1.0 - progress).powi(3),
            self.calendar_direction.get(),
        )
    }
}

struct Layout {
    user_h: f32,
    row_h: f32,
    media_h: f32,
    date_w: f32,
    calendar_w: f32,
    resources_w: f32,
    weather_w: f32,
    media_w: f32,
    shelf_h: f32,
}

fn layout(ui: &Ctx, page: Page) -> Layout {
    let t = ui.t;
    let shows = |section: &str| page == Page::Weather || ui.config.dashboard.shows(section);
    let dashboard = shows("dashboard");
    // Compact: the calendar's cell sets the panel's height and much of its
    // width.
    let cell = t.font.normal * 1.85;
    // Base the compact clock column on the widest abbreviated weekday in
    // the user's locale, so even long native abbreviations fit cleanly.
    static WEEKDAY_ABBREVIATION_CHARS: OnceLock<usize> = OnceLock::new();
    let weekday_chars = *WEEKDAY_ABBREVIATION_CHARS.get_or_init(|| {
        (0..7)
            .map(|day| format_date(2023, 1, day + 1, "ddd").chars().count())
            .max()
            .unwrap_or(2)
    }) as f32;
    let date_w = t
        .dash_date_width
        .max(weekday_chars * t.font.normal * theme::CALENDAR_WEEKDAY_WIDTH + t.padding.large * 2.0);
    // The cover style wants room: the song takes more width.
    let front = ui.config.dashboard.media_style != "classic";
    let media = if front {
        t.dash_media_width * 1.1
    } else {
        t.dash_media_width
    };
    let user_h = theme::PROFILE_AVATAR_HEIGHT + t.padding.large * 2.0;
    let row_h = cell * 7.0 + t.font.large * 2.0 + t.padding.large * 2.0;
    let column = t.font.normal * 10.5 + t.padding.large * 2.0;
    let shown = |on: bool, length: f32| if on { length } else { 0.0 };
    Layout {
        user_h: shown(dashboard || shows("weather"), user_h),
        row_h: shown(dashboard || shows("performance"), row_h),
        media_h: shown(shows("media"), user_h + t.spacing.medium + row_h),
        date_w: shown(dashboard, date_w),
        calendar_w: shown(dashboard, cell * 7.0 + t.padding.large * 2.0),
        resources_w: shown(shows("performance"), column),
        weather_w: shown(shows("weather"), column),
        media_w: shown(shows("media"), media),
        shelf_h: t.font.normal * 4.0,
    }
}

fn span(lengths: &[f32], gap: f32) -> f32 {
    let shown = lengths.iter().filter(|length| **length > 0.0);
    shown.clone().sum::<f32>() + gap * (shown.count() as f32 - 1.0).max(0.0)
}

/// The drawer's natural size: the sections the user chose, or all of them for
/// the forecast.
pub fn size(ui: &Ctx, page: Page) -> (f32, f32) {
    let t = ui.t;
    let l = layout(ui, page);
    let gap = t.spacing.medium;
    let left = span(&[l.date_w, l.calendar_w, l.resources_w], gap).max(l.weather_w);
    let w = span(&[left, l.media_w], gap) + t.padding.large * 2.0;
    let main_h = span(&[l.user_h, l.row_h], gap).max(l.media_h);
    let h = main_h + gap + l.shelf_h + t.padding.large * 2.0;
    (w, h)
}

/// Kept for the drawer's placement: the forecast takes the room of every
/// section, so with all of them shown there is no jump when the weather card
/// opens its full page.
pub fn animated_size(ui: &Ctx, dash: &DashState, _now: Instant) -> (f32, f32) {
    size(ui, dash.page)
}

pub fn draw(ui: &mut Ui, rect: Rect, dash: &DashState) {
    let t = *ui.t;
    let area = rect.inset(t.padding.large);
    let (progress, direction) = dash.transition(ui.now);
    let before = ui.p.opacity;
    ui.p.opacity *= progress;
    let body = Rect::new(
        area.x + direction * (1.0 - progress) * t.spacing.large_increased,
        area.y,
        area.w,
        area.h,
    );
    match dash.page {
        Page::Weather => weather_page(ui, body),
        Page::Dashboard => dashboard_page(ui, body, dash),
    }
    ui.p.opacity = before;
}

/// The full weather forecast: a back button and a refresh button over it.
fn weather_page(ui: &mut Ui, area: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let gap = t.spacing.medium;
    let head = t.font.normal * 2.6;
    ui.icon_button(
        Rect::new(area.x, area.y, head, head),
        icons::CHEVRON_LEFT,
        t.icon.medium,
        0.0,
        Some(pal.surface_container_high),
        pal.on_surface_variant,
        Action::DashboardPage(Page::Dashboard),
    );
    ui.icon_button(
        Rect::new(area.right() - head, area.y, head, head),
        icons::CACHED,
        t.icon.medium,
        0.0,
        Some(pal.surface_container_high),
        pal.on_surface_variant,
        Action::RefreshWeather,
    );
    ui.p.text(
        word("tab_weather"),
        Rect::new(
            area.x + head + gap,
            area.y,
            area.w - head * 2.0 - gap * 2.0,
            head,
        ),
        TextStyle::new(t.font.large).weight(600.0),
        pal.on_surface,
    );
    let body = Rect::new(area.x, area.y + head + gap, area.w, area.h - head - gap);
    super::weather::page(ui, body);
}

fn dashboard_page(ui: &mut Ui, area: Rect, dash: &DashState) {
    let t = *ui.t;
    let l = layout(&ui.ctx(), Page::Dashboard);
    let shows = |section: &str| ui.config.dashboard.shows(section);
    let (show_dashboard, show_media, show_performance, show_weather) = (
        shows("dashboard"),
        shows("media"),
        shows("performance"),
        shows("weather"),
    );
    let gap = t.spacing.medium;
    let shelf = Rect::new(area.x, area.bottom() - l.shelf_h, area.w, l.shelf_h);
    super::shelf::draw(ui, shelf);
    let area = Rect::new(area.x, area.y, area.w, area.h - l.shelf_h - gap);
    let media_x = area.right() - l.media_w;
    let main_right = if show_media {
        media_x - gap
    } else {
        area.right()
    };
    let main_w = main_right - area.x;
    // The weather summary gets a little room for its icon badge and its
    // temperature; the profile card keeps the rest of the top row.
    let weather_w = if show_dashboard {
        (main_w * 0.32).max(l.date_w * 1.2).min(main_w * 0.40)
    } else {
        main_w
    };
    let top_h = if show_dashboard || show_performance {
        l.user_h
    } else {
        area.h
    };
    let weather = Rect::new(area.x, area.y, weather_w, top_h);
    let user_x = if show_weather {
        weather.right() + gap
    } else {
        area.x
    };
    let user = Rect::new(user_x, area.y, (main_right - user_x).max(1.0), l.user_h);
    let row_y = if show_dashboard || show_weather {
        area.y + l.user_h + gap
    } else {
        area.y
    };
    let row_h = area.bottom() - row_y;
    let date = Rect::new(area.x, row_y, l.date_w, row_h);
    let calendar_x = date.right() + gap;
    let calendar = Rect::new(calendar_x, row_y, l.calendar_w, row_h);
    let resources_x = if show_dashboard {
        calendar.right() + gap
    } else {
        area.x
    };
    let resources = Rect::new(resources_x, row_y, main_right - resources_x, row_h);
    let media = Rect::new(media_x, area.y, l.media_w, area.h);
    if show_weather {
        super::weather::summary(ui, weather);
    }
    if show_dashboard {
        user_card(ui, user);
        date_card(ui, date);
        calendar_card(ui, calendar, dash);
    }
    if show_performance {
        resources_card(ui, resources, dash);
    }
    if show_media {
        media_card(ui, media);
    }
}

fn user_card(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.card(rect, t.rounding.extra_large);
    let side = rect.h - t.padding.large * 2.0;
    let avatar = Rect::new(
        rect.x + t.padding.large,
        rect.y + t.padding.large,
        side,
        side,
    );
    if let Some(image) = ui.state.avatar.clone() {
        ui.p.image(state::image_key("avatar"), &image, avatar, side / 2.0);
    } else {
        ui.p.circle(
            avatar.x + side / 2.0,
            avatar.y + side / 2.0,
            side / 2.0,
            pal.primary_container,
        );
        ui.p.icon(
            icons::ACCOUNT_CIRCLE,
            avatar.x + side / 2.0,
            avatar.y + side / 2.0,
            side * 0.7,
            1.0,
            pal.on_primary_container,
        );
    }
    let x = avatar.right() + t.spacing.large;
    let w = (rect.right() - t.padding.large - x).max(1.0);
    // Name, how long the machine has been on, and which Windows: three
    // lines beside the avatar, with the whole card's width for them.
    let name = ui.state.user_name.clone();
    let name_style = TextStyle::new(t.font.large).weight(600.0);
    let name_h = t.font.large * 1.3;
    let line_font = t.font.smaller;
    let line_h = line_font * 1.45;
    let system = norbanner_shell::system::windows_name().map(|name| {
        let name = short_windows_name(&name);
        match norbanner_shell::system::windows_build_number() {
            Some(build) => format!("{name} · {} {build}", text().os_build),
            None => name,
        }
    });
    let lines = if system.is_some() { 2.0 } else { 1.0 };
    let group_h = name_h + line_h * lines + t.spacing.extra_small;
    let mut y = rect.y + (rect.h - group_h) / 2.0;
    ui.p.text(
        &name,
        Rect::new(x, y, w, name_h),
        name_style,
        pal.on_surface,
    );
    y += name_h + t.spacing.extra_small;
    let uptime = format!("{} {}", text().up_for, format_uptime(cached_uptime(ui.now)));
    let info = [
        Some((icons::SCHEDULE, uptime, pal.tertiary)),
        system.map(|s| (icons::SETTINGS, s, pal.primary)),
    ];
    for (glyph, label, ink) in info.into_iter().flatten() {
        ui.p.icon(
            glyph,
            x + t.icon.small / 2.0,
            y + line_h / 2.0,
            t.icon.small * 0.9,
            0.0,
            ink,
        );
        let tx = x + t.icon.small + t.spacing.small;
        ui.p.text(
            &label,
            Rect::new(tx, y, (x + w - tx).max(1.0), line_h),
            TextStyle::new(line_font),
            pal.on_surface_variant,
        );
        y += line_h;
    }
}

fn cached_uptime(now: Instant) -> Duration {
    static CACHE: OnceLock<Mutex<Option<(Instant, Duration)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let Ok(mut cached) = cache.lock() else {
        return norbanner_shell::sysinfo::uptime();
    };
    if let Some((sampled, uptime)) = *cached
        && now.saturating_duration_since(sampled) < theme::UPTIME_REFRESH
    {
        return uptime;
    }
    let uptime = norbanner_shell::sysinfo::uptime();
    *cached = Some((now, uptime));
    uptime
}

fn format_uptime(uptime: std::time::Duration) -> String {
    let s = text();
    let minutes = uptime.as_secs() / 60;
    let (days, hours, mins) = (minutes / 1440, (minutes / 60) % 24, minutes % 60);
    let unit = |n: u64, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    if days > 0 {
        format!(
            "{}, {}",
            unit(days, s.day, s.days),
            unit(hours, s.hour, s.hours)
        )
    } else if hours > 0 {
        format!(
            "{}, {}",
            unit(hours, s.hour, s.hours),
            unit(mins, s.minute, s.minutes)
        )
    } else {
        unit(mins, s.minute, s.minutes)
    }
}

fn date_card(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.card(rect, t.rounding.large);
    ui.click(rect, Action::OpenDateSettings);
    let clock = ui.state.clock;
    let twelve = ui.config.services.use_twelve_hour_clock;
    let big = TextStyle::new(t.font.extra_large * 1.25)
        .weight(600.0)
        .center();
    let line = big.size * 1.2;
    let total = line * 2.0 + t.font.normal * 1.6 + t.font.normal * 1.4 + t.spacing.small * 2.0;
    let mut y = rect.y + (rect.h - total) / 2.0;
    ui.p.text(
        &clock.hour_text(twelve),
        Rect::new(rect.x, y, rect.w, line),
        big,
        pal.secondary,
    );
    y += line;
    ui.p.text(
        "•••",
        Rect::new(rect.x, y - line * 0.25, rect.w, line * 0.5),
        TextStyle::new(t.font.small).center(),
        pal.primary,
    );
    ui.p.text(
        &format!("{:02}", clock.minute),
        Rect::new(rect.x, y, rect.w, line),
        big,
        pal.secondary,
    );
    y += line + t.spacing.small;
    let weekday = format_date(clock.year, clock.month, clock.day, "ddd");
    let day = format_date(clock.year, clock.month, clock.day, "d MMM");
    let weekday_font = t.font.normal.min(
        (rect.w / (weekday.chars().count().max(1) as f32 * theme::CALENDAR_WEEKDAY_WIDTH))
            .max(t.font.small),
    );
    ui.p.text(
        &weekday,
        Rect::new(rect.x, y, rect.w, t.font.normal * 1.6),
        TextStyle::new(weekday_font).weight(500.0).center(),
        pal.tertiary,
    );
    y += t.font.normal * 1.6;
    ui.p.text(
        &day,
        Rect::new(rect.x, y, rect.w, t.font.normal * 1.4),
        TextStyle::new(t.font.smaller).center(),
        pal.on_surface_variant,
    );
}

fn calendar_card(ui: &mut Ui, rect: Rect, dash: &DashState) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.card(rect, t.rounding.extra_large);
    let today = ui.state.clock;
    let (year, month) = calendar::add_months(today.year, today.month, dash.month_offset);
    let area = rect.inset(t.padding.large);
    ui.scroll(rect, Action::CalendarMonth(0));
    let (month_progress, month_direction) = dash.calendar_transition(ui.now);

    // Header: month name between previous/next buttons.
    let header_h = t.font.large * theme::CALENDAR_MONTH_HEADER_EM;
    let title = format_date(year, month, 1, "MMMM yyyy");
    let button = header_h * theme::CALENDAR_BUTTON_EM;
    ui.icon_button(
        Rect::new(area.x, area.y + (header_h - button) / 2.0, button, button),
        icons::CHEVRON_LEFT,
        t.icon.medium,
        0.0,
        None,
        pal.tertiary,
        Action::CalendarMonth(-1),
    );
    ui.icon_button(
        Rect::new(
            area.right() - button,
            area.y + (header_h - button) / 2.0,
            button,
            button,
        ),
        icons::CHEVRON_RIGHT,
        t.icon.medium,
        0.0,
        None,
        pal.tertiary,
        Action::CalendarMonth(1),
    );
    let title_rect = Rect::new(area.x + button, area.y, area.w - button * 2.0, header_h);
    let month_slide = month_direction * (1.0 - month_progress) * t.spacing.large_increased;
    ui.p.clip(area);
    let opacity = ui.p.opacity;
    ui.p.opacity *= month_progress;
    ui.click(
        Rect::new(
            title_rect.x + month_slide,
            title_rect.y,
            title_rect.w,
            title_rect.h,
        ),
        Action::CalendarMonth(-dash.month_offset),
    );
    ui.p.text(
        &title,
        Rect::new(
            title_rect.x + month_slide,
            title_rect.y,
            title_rect.w,
            title_rect.h,
        ),
        TextStyle::new(t.font.normal).weight(500.0).center(),
        pal.primary,
    );

    let first = state::first_weekday();
    let cell = area.w / 7.0;
    let mut y = area.y + header_h;
    // Weekday initials.
    for i in 0..7u32 {
        let wd = (first + i) % 7;
        // 2023-01-01 was a Sunday: day 1 + wd is that weekday.
        let name = format_date(2023, 1, 1 + wd, "ddd");
        let short = name;
        let weekday_font = t.font.smaller.min(
            (cell / (short.chars().count().max(1) as f32 * theme::CALENDAR_WEEKDAY_WIDTH))
                .max(t.font.small),
        );
        let c = if wd == 0 || wd == 6 {
            pal.secondary
        } else {
            pal.on_surface_variant
        };
        ui.p.text(
            &short,
            Rect::new(
                area.x + cell * i as f32 + month_slide,
                y,
                cell,
                cell * theme::CALENDAR_WEEKDAY_ROW_EM,
            ),
            TextStyle::new(weekday_font).weight(500.0).center(),
            c,
        );
    }
    y += cell * theme::CALENDAR_WEEKDAY_ROW_EM;
    let rows = (area.bottom() - y) / theme::CALENDAR_ROWS;
    for (i, day) in calendar::grid(year, month, first).iter().enumerate() {
        let col = (i % 7) as f32;
        let row = (i / 7) as f32;
        let cell_rect = Rect::new(
            area.x + col * cell + month_slide,
            y + row * rows,
            cell,
            rows,
        );
        let is_today = day.in_month && dash.month_offset == 0 && day.day == today.day;
        let mut colour = if day.in_month {
            pal.on_surface
        } else {
            pal.on_surface_variant
                .with_alpha(theme::CALENDAR_MUTED_ALPHA)
        };
        if is_today {
            let side = cell.min(rows) * theme::TODAY_MARKER_DIAMETER;
            let (cx, cy) = cell_rect.center();
            ui.p.circle(cx, cy, side / 2.0, pal.primary);
            colour = pal.on_primary;
        }
        let style =
            TextStyle::new(t.font.smaller)
                .center()
                .weight(if is_today { 600.0 } else { 400.0 });
        ui.p.text(&day.day.to_string(), cell_rect, style, colour);
    }
    ui.p.opacity = opacity;
    ui.p.unclip();
}

/// The performance meters: three channel strips, each with a tonal icon, its
/// name, the live percentage and a vertical bar that fills from the bottom.
/// Values glide to their new level instead of jumping.
fn resources_card(ui: &mut Ui, rect: Rect, dash: &DashState) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.card(rect, t.rounding.extra_large);

    let usage = ui.state.usage;
    let targets = [
        usage.cpu_available.then_some(usage.cpu.clamp(0.0, 1.0)),
        (usage.memory_total > 0).then_some(usage.memory().clamp(0.0, 1.0)),
        (usage.disk_total > 0).then_some(usage.disk().clamp(0.0, 1.0)),
    ];
    let values = dash.performance_values(targets, ui.now);
    let accents = [
        pal.primary,
        if targets[1].is_some_and(|v| v >= theme::PERFORMANCE_MEMORY_WARNING) {
            pal.error
        } else {
            pal.secondary
        },
        if targets[2].is_some_and(|v| v >= theme::PERFORMANCE_STORAGE_WARNING) {
            pal.error
        } else {
            pal.tertiary
        },
    ];
    // Each meter is told by its icon (chip, memory, drive) rather than a
    // title, which kept the panel wide.
    let glyphs = [icons::MEMORY, icons::MEMORY_ALT, icons::HARD_DRIVE];

    let area = rect.inset(t.padding.medium);
    let gap = t.spacing.small;
    let column_w = (area.w - gap * 2.0) / 3.0;
    for index in 0..3 {
        let tile = Rect::new(
            area.x + index as f32 * (column_w + gap),
            area.y,
            column_w,
            area.h,
        );
        ui.p.rect(
            tile,
            t.rounding.large,
            pal.surface_container_high.fade(theme::TILE_ALPHA),
        );
        let accent = accents[index];
        let cx = tile.center().0;
        let label_y = tile.y + t.padding.medium;
        let label_h = t.font.small * 1.35;
        ui.p.icon(
            glyphs[index],
            cx,
            label_y + label_h / 2.0,
            t.icon.small,
            0.0,
            pal.on_surface_variant,
        );

        let value = values[index];
        let percent = value.map_or_else(|| "—".to_string(), |v| format!("{:.0}%", v * 100.0));
        let pct_y = label_y + label_h + t.spacing.extra_small;
        let pct_h = t.font.normal * 1.75;
        // The number in the text colour (the accent stays on the bar), as
        // big as the column lets "100%" fit whole.
        let room = tile.w - t.padding.small * 2.0;
        let mut size = t.font.normal * 1.45;
        let widest =
            ui.p.measure("100%", TextStyle::new(size).weight(800.0))
                .0
                .max(1.0);
        if widest > room {
            size *= room / widest;
        }
        ui.p.text(
            &percent,
            Rect::new(tile.x + 1.0, pct_y, tile.w - 2.0, pct_h),
            TextStyle::new(size).weight(800.0).center(),
            pal.on_surface,
        );
        // How much, under the share: memory and disk in use, in GB.
        let detail_y = pct_y + pct_h;
        let detail_h = t.font.small * 1.2;
        let used = match index {
            1 => (usage.memory_total > 0).then_some(usage.memory_used),
            2 => (usage.disk_total > 0).then_some(usage.disk_used),
            _ => None,
        };
        if let Some(bytes) = used {
            ui.p.text(
                &gigabytes(bytes),
                Rect::new(tile.x + 2.0, detail_y, tile.w - 4.0, detail_h),
                TextStyle::new(t.font.small * 0.9).weight(600.0).center(),
                pal.on_surface_variant,
            );
        }

        // The bar: a tall rounded track with a faint quarter scale and a
        // gradient fill whose upper edge marks the current level.
        let track_top = detail_y + detail_h + t.spacing.small;
        let track_bottom = tile.bottom() - t.padding.medium;
        let track_h = (track_bottom - track_top).max(t.font.small);
        let bar_w = (tile.w * 0.24).clamp(t.dash_progress * 1.6, t.osd_slider_width * 1.1);
        for step in 1..4 {
            let y = track_top + track_h * (step as f32 / 4.0);
            ui.p.line(
                (tile.x + t.padding.small, y),
                (tile.right() - t.padding.small, y),
                1.0,
                pal.on_surface.with_alpha(0.05),
            );
        }
        let track = Rect::new(cx - bar_w / 2.0, track_top, bar_w, track_h);
        ui.p.rect(track, bar_w / 2.0, pal.on_surface.with_alpha(0.09));
        if let Some(value) = value {
            let filled = (track.h * value.clamp(0.0, 1.0)).max(bar_w).min(track.h);
            let fill = Rect::new(track.x, track.bottom() - filled, bar_w, filled);
            ui.p.rect_gradient(fill, bar_w / 2.0, accent, accent.with_alpha(0.55));
        }
    }
}

/// "Windows 11 CoreSingleLanguage" → "Windows 11": the edition is noise
/// on a one-line label. Names without a version number stay whole.
fn short_windows_name(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    match words
        .iter()
        .position(|w| w.chars().all(|c| c.is_ascii_digit()))
    {
        Some(i) => words[..=i].join(" "),
        None => name.to_string(),
    }
}

/// Bytes as gigabytes, short enough for a narrow meter: "8.1 GB", "349 GB".
fn gigabytes(bytes: u64) -> String {
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 100.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}

fn media_front(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let radius = t.rounding.extra_large * 2.0;
    ui.card(rect, radius);
    let widget = norbanner_config::Widget {
        kind: "music".into(),
        style: "front".into(),
        ..Default::default()
    };
    super::widgets::music_front_at(ui, &widget, rect, rect.inset(t.padding.large), radius);
    // The lyrics switch, readable over any cover.
    let lyrics_on = ui.config.dashboard.lyrics;
    let switch = t.icon.medium + t.padding.small * 2.0;
    ui.icon_button(
        Rect::new(
            rect.right() - switch - t.padding.medium,
            rect.y + t.padding.medium,
            switch,
            switch,
        ),
        icons::MUSIC_NOTE,
        t.icon.medium,
        if lyrics_on { 1.0 } else { 0.0 },
        Some(if lyrics_on {
            pal.secondary_container
        } else {
            norbanner_theme::Color::rgba(0.0, 0.0, 0.0, 0.4)
        }),
        if lyrics_on {
            pal.on_secondary_container
        } else {
            norbanner_theme::Color::rgba(1.0, 1.0, 1.0, 0.92)
        },
        Action::ToggleLyrics,
    );
}

fn media_card(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    if ui.config.dashboard.media_style != "classic" {
        media_front(ui, rect);
        return;
    }
    ui.card(rect, t.rounding.extra_large * 2.0);
    let track = ui.state.media.clone();
    let cover = t.dash_cover.min(rect.w - t.padding.large * 2.0);
    let (cx, _) = rect.center();
    let cy = rect.y + t.padding.large * 1.5 + cover / 2.0;
    // Progress arc around the cover: half a turn, starting bottom-left.
    let ring = cover / 2.0 + t.dash_progress * 1.5;
    let sweep = std::f32::consts::PI;
    let start = std::f32::consts::PI * 1.25;
    ui.p.arc(
        cx,
        cy,
        ring,
        start,
        sweep,
        t.dash_progress,
        pal.secondary_container,
    );
    if let Some(track) = &track
        && let Some(timeline) = track.timeline
    {
        let duration = timeline.duration.as_secs_f32();
        if duration > 0.0 {
            let progress =
                (timeline.position_at(Instant::now()).as_secs_f32() / duration).clamp(0.0, 1.0);
            ui.p.arc(
                cx,
                cy,
                ring,
                start,
                sweep * progress,
                t.dash_progress,
                pal.primary,
            );
        }
    }

    // A click on the cover brings the player forward (the lyrics switch,
    // after it, keeps its corner).
    if track.is_some() {
        ui.click(
            Rect::new(cx - cover / 2.0, cy - cover / 2.0, cover, cover),
            Action::OpenPlayer,
        );
    }
    // Lyrics island switch, in the corner: filled while it is on.
    let lyrics_on = ui.config.dashboard.lyrics;
    let switch = t.icon.medium + t.padding.small * 2.0;
    ui.icon_button(
        Rect::new(
            rect.right() - switch - t.padding.medium,
            rect.y + t.padding.medium,
            switch,
            switch,
        ),
        icons::MUSIC_NOTE,
        t.icon.medium,
        if lyrics_on { 1.0 } else { 0.0 },
        lyrics_on.then_some(pal.secondary_container),
        if lyrics_on {
            pal.on_secondary_container
        } else {
            pal.on_surface_variant
        },
        Action::ToggleLyrics,
    );
    let cover_rect = Rect::new(cx - cover / 2.0, cy - cover / 2.0, cover, cover);
    match track.as_ref().and_then(|track| track.artwork.clone()) {
        Some(art) => {
            let key = state::image_key(&format!(
                "cover:{}:{}",
                track.as_ref().map_or("", |t| &t.title),
                art.width
            ));
            ui.p.image(key, &art, cover_rect, cover / 2.0);
        }
        None => {
            ui.p.circle(cx, cy, cover / 2.0, pal.surface_container_high);
            ui.p.icon(
                icons::MUSIC_NOTE,
                cx,
                cy,
                cover * 0.4,
                1.0,
                pal.on_surface_variant,
            );
        }
    }

    let mut y = cy + cover / 2.0 + t.spacing.extra_large;
    let text_w = rect.w - t.padding.large * 2.0;
    let x = rect.x + t.padding.large;
    let s = text();
    let (title, artist) = match &track {
        Some(track) => (
            track.title.clone(),
            if track.artist.is_empty() {
                s.unknown_artist.to_string()
            } else {
                track.artist.clone()
            },
        ),
        None => (s.nothing_playing.to_string(), String::new()),
    };
    ui.p.text(
        &title,
        Rect::new(x, y, text_w, t.font.normal * 1.6),
        TextStyle::new(t.font.normal).weight(500.0).center(),
        pal.primary,
    );
    y += t.font.normal * 1.6;
    ui.p.text(
        &artist,
        Rect::new(x, y, text_w, t.font.normal * 1.4),
        TextStyle::new(t.font.smaller).center(),
        pal.secondary,
    );
    y += t.font.normal * 1.4 + t.spacing.medium;

    // Previous, play/pause, next.
    let button = t.icon.large + t.padding.small * 2.0;
    let playing = track.as_ref().is_some_and(|t| t.playing);
    let row_w = button * 3.0 + t.spacing.small * 2.0;
    let mut bx = cx - row_w / 2.0;
    let controls = [
        (
            icons::SKIP_PREVIOUS,
            Control::Previous,
            track.as_ref().is_some_and(|t| t.previous),
        ),
        (
            if playing {
                icons::PAUSE
            } else {
                icons::PLAY_ARROW
            },
            Control::PlayPause,
            track.as_ref().is_some_and(|t| t.toggle),
        ),
        (
            icons::SKIP_NEXT,
            Control::Next,
            track.as_ref().is_some_and(|t| t.next),
        ),
    ];
    for (glyph, control, enabled) in controls {
        let b = Rect::new(bx, y, button, button);
        let is_play = control == Control::PlayPause;
        let (bg, fg) = if is_play {
            (Some(pal.primary), pal.on_primary)
        } else {
            (None, pal.on_surface)
        };
        if enabled {
            ui.icon_button(b, glyph, t.icon.large, 1.0, bg, fg, Action::Media(control));
        } else {
            let (bcx, bcy) = b.center();
            ui.p.icon(glyph, bcx, bcy, t.icon.large, 1.0, pal.outline);
        }
        bx += button + t.spacing.small;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_name_drops_the_edition() {
        assert_eq!(
            short_windows_name("Windows 11 CoreSingleLanguage"),
            "Windows 11"
        );
        assert_eq!(short_windows_name("Windows 11 Pro"), "Windows 11");
        assert_eq!(short_windows_name("Windows Server"), "Windows Server");
    }

    #[test]
    fn gigabytes_stay_short() {
        assert_eq!(gigabytes(8_700_000_000), "8.1 GB");
        assert_eq!(gigabytes(374_500_000_000), "349 GB");
    }

    #[test]
    fn hidden_cards_take_neither_room_nor_a_gap() {
        assert_eq!(span(&[10.0, 0.0, 20.0], 5.0), 35.0);
        assert_eq!(span(&[0.0, 7.0], 5.0), 7.0);
        assert_eq!(span(&[0.0, 0.0], 5.0), 0.0);
    }

    #[test]
    fn calendar_month_changes_slide_and_finish() {
        let now = Instant::now();
        let dash = DashState {
            month_offset: 1,
            ..DashState::default()
        };

        assert!(dash.animating(now));
        let (progress, direction) = dash.calendar_transition(now);
        assert_eq!(direction, 1.0);
        assert!(progress < 1.0);

        let later = now + Duration::from_millis(300);
        let (progress, _) = dash.calendar_transition(later);
        assert_eq!(progress, 1.0);
        assert!(!dash.animating(later));
    }
}
