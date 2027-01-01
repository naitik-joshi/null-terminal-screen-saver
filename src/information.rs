mod battery;
mod clock;
mod weather;

use std::{
    fmt::Write,
    path::Path,
    time::{Duration, Instant},
};

use chrono::{DateTime, Local, Timelike};

use crate::{
    config::{ClockFormat, ClockStyle, Config, DateStyle, Layout, Mode, WeatherUnit},
    scene::Exhibit,
    terminal::Frame,
    theme::shade,
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Format {
    clock: bool,
    date: bool,
    time: ClockFormat,
    seconds: bool,
    date_style: DateStyle,
}

pub struct Information {
    due: Instant,
    format: Option<Format>,
    time: String,
    previous_time: String,
    hands: [(f32, f32); 3],
    flip: Option<(Instant, Instant)>,
    date: String,
    weather: weather::Weather,
    battery: battery::Battery,
    weather_line: String,
    units: Option<(WeatherUnit, bool)>,
    /// Drawn on its own and then laid over the scene.
    sheet: Option<Frame>,
}

impl Information {
    pub fn new(now: Instant, config: Option<&Path>) -> Self {
        Self {
            due: now,
            format: None,
            time: String::with_capacity(12),
            previous_time: String::with_capacity(12),
            hands: [(0.0, -1.0); 3],
            flip: None,
            date: String::with_capacity(30),
            weather: weather::Weather::new(now, config),
            weather_line: String::with_capacity(36),
            battery: battery::Battery::new(now),
            units: None,
            sheet: None,
        }
    }

    pub fn deadline(&self, config: &Config) -> Option<Instant> {
        [
            (config.clock || config.identity.date).then_some(self.due),
            self.weather.deadline(),
            self.flip.map(|(_, next)| next),
            self.battery.deadline(Instant::now(), config.battery),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub fn update(&mut self, now: Instant, config: &Config, opted_in: bool) -> bool {
        let mut changed = self.battery.update(now, config.battery);
        let location = opted_in.then_some(config.weather_location.as_str());
        let units = (config.weather_unit, config.ascii);
        if self.weather.update(now, location) || self.units != Some(units) {
            self.units = Some(units);
            self.weather.text(units.0, units.1, &mut self.weather_line);
            changed = true;
        }
        if config.clock_style == ClockStyle::Flip && config.clock {
            if let Some((started, next)) = self.flip
                && now >= next
            {
                changed = true;
                self.flip = (now.duration_since(started) < clock::FLIP_TIME)
                    .then_some((started, now + Duration::from_millis(17)));
            }
        } else {
            self.flip = None;
        }
        let format = Format {
            clock: config.clock,
            date: config.identity.date,
            time: config.clock_format,
            seconds: config.clock_seconds,
            date_style: config.date_style,
        };
        if !format.clock && !format.date {
            let was_visible = self.format.take().is_some();
            self.time.clear();
            self.date.clear();
            return was_visible || changed;
        }
        if self.format == Some(format) && now < self.due {
            return changed;
        }
        self.format = Some(format);
        let local = Local::now();
        self.previous_time.clone_from(&self.time);
        format_local(local, format, &mut self.time, &mut self.date);
        if format.clock {
            self.hands = clock::hands(
                local.hour(),
                local.minute(),
                if format.seconds { local.second() } else { 0 },
            );
            if config.clock_style == ClockStyle::Flip
                && !self.previous_time.is_empty()
                && self.time != self.previous_time
            {
                self.flip = Some((now, now + Duration::from_millis(17)));
            }
        }
        let millis = u64::from(local.timestamp_subsec_millis());
        let wait = if format.clock && format.seconds {
            1_000 - millis
        } else {
            60_000 - u64::from(local.second()) * 1_000 - millis
        };
        self.due = now + Duration::from_millis(wait.max(5));
        true
    }

    pub fn draw(&mut self, frame: &mut Frame, config: &Config, now: Instant) {
        let fits = |sheet: &Frame| (sheet.w, sheet.h) == (frame.w, frame.h);
        let mut sheet = self
            .sheet
            .take()
            .filter(fits)
            .unwrap_or_else(|| Frame::new(frame.w as u16, frame.h as u16));
        sheet.clear();
        self.compose(&mut sheet, config, now);
        frame.overlay(&sheet);
        self.sheet = Some(sheet);
    }

    fn compose(&self, frame: &mut Frame, config: &Config, now: Instant) {
        let has_clock = !self.time.is_empty();
        let exhibit = Exhibit::of(config);
        // In a small window big digits would cover half of a drawing.
        // A short window has no corner to spare for tall figures.
        let crowded = frame.h < 22 || exhibit.is_some() && (frame.w < 112 || frame.h < 30);
        let wanted = if crowded {
            ClockStyle::Compact
        } else {
            config.clock_style
        };
        let (style, size) = clock::fit(wanted, &self.time, frame.w, frame.h);
        let height = if has_clock { size.1 } else { 0 };
        let meta = [
            self.date.as_str(),
            self.weather_line.as_str(),
            self.battery.text(),
        ];
        let height = height + meta.iter().filter(|text| !text.is_empty()).count() as i32;
        if height == 0 {
            return;
        }
        let mode = config.scene;
        let seat = exhibit.map(|exhibit| exhibit.seats().0);
        let layout = match (config.information_layout, mode) {
            (Layout::Auto, Mode::Records | Mode::Worlds) => seat.unwrap_or_default(),
            (Layout::Auto, Mode::Identity | Mode::Dimension) => Layout::BottomRight,
            (Layout::Auto, Mode::Rain) => Layout::Center,
            (Layout::Auto, Mode::Spectrum | Mode::Orbit | Mode::Galaxy | Mode::Singularity) => {
                Layout::TopRight
            }
            (Layout::Auto, Mode::Inferno) => Layout::Top,
            (manual, _) => manual,
        };
        let top = match layout {
            Layout::Top | Layout::TopLeft | Layout::TopRight if mode == Mode::Inferno => {
                2 + 3 * i32::from(config.identity.visible)
            }
            Layout::Top | Layout::TopLeft | Layout::TopRight => 2,
            Layout::Bottom | Layout::BottomLeft | Layout::BottomRight => frame.h - height - 3,
            _ => (frame.h - height) / 2,
        }
        .clamp(0, (frame.h - height).max(0));
        let grid_width = frame.w;
        let align = |w: i32| {
            match layout {
                Layout::TopLeft | Layout::BottomLeft => 2,
                Layout::TopRight | Layout::BottomRight => grid_width - 2 - w,
                _ => (grid_width - w) / 2,
            }
            .max(0)
        };
        let mut row = top;
        if has_clock {
            let x = align(size.0);
            if style == ClockStyle::Analog {
                clock::analog(frame, (x, row), (size.0, size.1 - 1), &self.hands, config);
                frame.text(
                    x + (size.0 - self.time.len() as i32).max(0) / 2,
                    row + size.1 - 1,
                    &self.time,
                    size.0,
                    shade(4, 0.68),
                    config.ascii,
                );
            } else if style == ClockStyle::Compact {
                frame.text(x, row, &self.time, size.0, shade(4, 0.92), config.ascii);
            } else {
                let flip = self.flip.map(|(from, _)| {
                    (
                        self.previous_time.as_str(),
                        now.saturating_duration_since(from).as_secs_f32()
                            / clock::FLIP_TIME.as_secs_f32(),
                    )
                });
                clock::digital(frame, (x, row), &self.time, style, config.ascii, flip);
            }
            row += size.1;
        }
        for text in meta.into_iter().filter(|text| !text.is_empty()) {
            let w = (text.chars().count() as i32).min(frame.w);
            let x = align(w);
            frame.text(x, row, text, w, shade(0, 0.79), config.ascii);
            row += 1;
        }
    }
}

fn format_local<T: chrono::TimeZone>(
    local: DateTime<T>,
    style: Format,
    time: &mut String,
    date: &mut String,
) where
    T::Offset: std::fmt::Display,
{
    time.clear();
    date.clear();
    if style.clock {
        let pattern = match (style.time, style.seconds) {
            (ClockFormat::Hour24, false) => "%H:%M",
            (ClockFormat::Hour24, true) => "%H:%M:%S",
            (ClockFormat::Hour12, false) => "%I:%M %p",
            (ClockFormat::Hour12, true) => "%I:%M:%S %p",
        };
        let _ = write!(time, "{}", local.format(pattern));
    }
    if style.date {
        let pattern = match style.date_style {
            DateStyle::Weekday => "%A, %d %b %Y",
            DateStyle::DayMonthYear => "%a %d/%m/%Y",
            DateStyle::MonthDayYear => "%a %m/%d/%Y",
        };
        let _ = write!(date, "{}", local.format(pattern));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn formats_clock_and_date_independently() {
        let at = Utc.with_ymd_and_hms(2026, 11, 30, 16, 3, 9).unwrap();
        let mut time = String::new();
        let mut date = String::new();
        let style = Format {
            clock: true,
            date: true,
            time: ClockFormat::Hour12,
            seconds: true,
            date_style: DateStyle::DayMonthYear,
        };
        format_local(at, style, &mut time, &mut date);
        assert_eq!(time, "04:03:09 PM");
        assert_eq!(date, "Mon 30/11/2026");
        format_local(
            at,
            Format {
                clock: false,
                ..style
            },
            &mut time,
            &mut date,
        );
        assert!(time.is_empty());
    }
}
