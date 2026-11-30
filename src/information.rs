mod battery;
mod weather;

use std::{
    fmt::Write,
    path::Path,
    time::{Duration, Instant},
};

use chrono::{DateTime, Local, Timelike};

use crate::{
    config::{ClockFormat, ClockStyle, Config, DateStyle, Layout, Mode, WeatherUnit},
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
    date: String,
    weather: weather::Weather,
    battery: battery::Battery,
    weather_line: String,
    units: Option<(WeatherUnit, bool)>,
}

impl Information {
    pub fn new(now: Instant, config: Option<&Path>) -> Self {
        Self {
            due: now,
            format: None,
            time: String::with_capacity(12),
            date: String::with_capacity(30),
            weather: weather::Weather::new(now, config),
            weather_line: String::with_capacity(36),
            battery: battery::Battery::new(now),
            units: None,
        }
    }

    pub fn deadline(&self, config: &Config) -> Option<Instant> {
        [
            (config.clock || config.identity.date).then_some(self.due),
            self.weather.deadline(),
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
        format_local(local, format, &mut self.time, &mut self.date);
        let millis = u64::from(local.timestamp_subsec_millis());
        let wait = if format.clock && format.seconds {
            1_000 - millis
        } else {
            60_000 - u64::from(local.second()) * 1_000 - millis
        };
        self.due = now + Duration::from_millis(wait.max(5));
        true
    }

    pub fn draw(&self, frame: &mut Frame, config: &Config) {
        let has_clock = !self.time.is_empty();
        let large = has_clock
            && config.clock_style == ClockStyle::Large
            && frame.w > (self.time.len() as i32 * 4 + 6)
            && frame.h > 12;
        let height = if large { 5 } else { i32::from(has_clock) };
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
        let layout = match (config.information_layout, mode) {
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
        let ink = shade(4, 0.92);
        if has_clock {
            if large {
                let (digits, suffix) = self.time.split_once(' ').unwrap_or((&self.time, ""));
                let w = digits.len() as i32 * 4 - 1 + i32::from(!suffix.is_empty()) * 3;
                let x = align(w);
                frame.erase(x, row, w, 5);
                for (i, ch) in digits.bytes().enumerate() {
                    let glyph = if config.ascii { '#' } else { '█' };
                    const DIGITS: [u16; 11] = [
                        0b111_101_101_101_111,
                        0b010_110_010_010_111,
                        0b111_001_111_100_111,
                        0b111_001_111_001_111,
                        0b101_101_111_001_001,
                        0b111_100_111_001_111,
                        0b111_100_111_101_111,
                        0b111_001_001_010_010,
                        0b111_101_111_101_111,
                        0b111_101_111_001_111,
                        0b000_010_000_010_000,
                    ];
                    let bits = DIGITS[if ch == b':' {
                        10
                    } else {
                        usize::from(ch - b'0')
                    }];
                    for y in 0..5 {
                        for col in 0..3 {
                            if bits & (1 << (14 - y * 3 - col)) != 0 {
                                frame.put(x + i as i32 * 4 + col, row + y, glyph, ink);
                            }
                        }
                    }
                }
                frame.text(
                    x + digits.len() as i32 * 4,
                    row + 4,
                    suffix,
                    2,
                    ink,
                    config.ascii,
                );
                row += 5;
            } else {
                let w = (self.time.len() as i32).min(frame.w);
                let x = align(w);
                frame.erase(x, row, w, 1);
                frame.text(x, row, &self.time, w, ink, config.ascii);
                row += 1;
            }
        }
        for text in meta.into_iter().filter(|text| !text.is_empty()) {
            let w = (text.chars().count() as i32).min(frame.w);
            let x = align(w);
            frame.erase(x, row, w, 1);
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
