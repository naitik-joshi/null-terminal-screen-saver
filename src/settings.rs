use std::{fmt::Write, ops::Range};

use clap::ValueEnum;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::{
    config::{Config, FrameRate, TEXT_LIMIT, safe_char, step},
    terminal::Frame,
    theme::shade,
};

#[derive(Clone, Copy)]
enum Field {
    Scene,
    Theme,
    ExtendedPalettes,
    Title,
    Subtitle,
    Secondary,
    Layout,
    Visible,
    Date,
    Intensity,
    Fps,
    Audio,
    Sensitivity,
    Spectrum,
    SpectrumColor,
    SpectrumPalette,
    Dimension,
    Record,
    World,
    Cycle,
    Interval,
    VariantCycle,
    VariantInterval,
    Showcase,
    Shuffle,
    Hud,
    Clock,
    Mouse,
    Exit,
    Ascii,
    ClockStyle,
    ClockFormat,
    ClockSeconds,
    DateStyle,
    InformationLayout,
    Weather,
    WeatherLocation,
    WeatherUnit,
    Battery,
    ShowFps,
    Restore,
}

const FIELDS: &[Field] = &[
    Field::Scene,
    Field::Theme,
    Field::Title,
    Field::Subtitle,
    Field::Secondary,
    Field::Layout,
    Field::Visible,
    Field::ExtendedPalettes,
    Field::Intensity,
    Field::Cycle,
    Field::Interval,
    Field::VariantCycle,
    Field::VariantInterval,
    Field::Showcase,
    Field::Shuffle,
    Field::Spectrum,
    Field::SpectrumColor,
    Field::SpectrumPalette,
    Field::Dimension,
    Field::Record,
    Field::World,
    Field::Audio,
    Field::Sensitivity,
    Field::Clock,
    Field::Date,
    Field::ClockStyle,
    Field::ClockFormat,
    Field::ClockSeconds,
    Field::DateStyle,
    Field::InformationLayout,
    Field::Weather,
    Field::WeatherLocation,
    Field::WeatherUnit,
    Field::Battery,
    Field::Hud,
    Field::ShowFps,
    Field::Fps,
    Field::Ascii,
    Field::Mouse,
    Field::Exit,
    Field::Restore,
];

impl Field {
    fn section(self) -> &'static str {
        match self {
            Self::Scene
            | Self::Intensity
            | Self::Spectrum
            | Self::SpectrumColor
            | Self::SpectrumPalette
            | Self::Dimension
            | Self::Record
            | Self::World
            | Self::Cycle
            | Self::Interval
            | Self::VariantCycle
            | Self::VariantInterval
            | Self::Showcase
            | Self::Shuffle => "Animations",
            Self::Theme
            | Self::ExtendedPalettes
            | Self::Title
            | Self::Subtitle
            | Self::Secondary
            | Self::Layout
            | Self::Visible => "Appearance",
            Self::Audio | Self::Sensitivity => "Audio",
            Self::Clock
            | Self::Date
            | Self::Hud
            | Self::ShowFps
            | Self::ClockStyle
            | Self::ClockFormat
            | Self::ClockSeconds
            | Self::DateStyle
            | Self::InformationLayout
            | Self::Weather
            | Self::WeatherLocation
            | Self::WeatherUnit
            | Self::Battery => "Information",
            Self::Fps | Self::Ascii => "Performance",
            Self::Mouse | Self::Exit | Self::Restore => "Behaviour",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Scene => "Default scene",
            Self::Theme => "Palette",
            Self::ExtendedPalettes => "Extended palettes",
            Self::Title => "Identity",
            Self::Subtitle => "Subtitle",
            Self::Secondary => "Secondary text",
            Self::Layout => "Identity placement",
            Self::Visible => "Show identity",
            Self::Date => "Show date",
            Self::Intensity => "Intensity",
            Self::Fps => "Frame rate",
            Self::Audio => "System audio",
            Self::Sensitivity => "Audio sensitivity",
            Self::Spectrum => "Spectrum style",
            Self::SpectrumColor => "Spectrum color",
            Self::SpectrumPalette => "Spectrum accents",
            Self::Dimension => "Dimension object",
            Self::Record => "Records piece",
            Self::World => "Worlds place",
            Self::Cycle => "Cycle scenes",
            Self::Interval => "Scene interval",
            Self::VariantCycle => "Cycle variants",
            Self::VariantInterval => "Variant interval",
            Self::Showcase => "Showcase all variants",
            Self::Shuffle => "Random startup",
            Self::Hud => "Show HUD",
            Self::Clock => "Show clock",
            Self::ClockStyle => "Clock size",
            Self::ClockFormat => "Clock format",
            Self::ClockSeconds => "Show seconds",
            Self::DateStyle => "Date format",
            Self::InformationLayout => "Information placement",
            Self::Weather => "Show weather",
            Self::WeatherLocation => "Weather city or lat,lon",
            Self::WeatherUnit => "Temperature unit",
            Self::Battery => "Show battery",
            Self::ShowFps => "Show FPS",
            Self::Mouse => "Mouse interaction",
            Self::Exit => "Exit on input",
            Self::Ascii => "ASCII / basic colour",
            Self::Restore => "Restore defaults",
        }
    }

    fn change(self, config: &mut Config, direction: isize) {
        let adjust = |value: i32, delta: i32, low: i32, high: i32| {
            (value + delta * direction as i32).clamp(low, high)
        };
        match self {
            Self::Scene => config.scene = step(config.scene, direction),
            Self::Theme => config.theme = config.theme.cycle(direction, config.extended_palettes),
            Self::ExtendedPalettes => config.extended_palettes = !config.extended_palettes,
            Self::Layout => config.identity.layout = step(config.identity.layout, direction),
            Self::Visible => config.identity.visible = !config.identity.visible,
            Self::Date => config.identity.date = !config.identity.date,
            Self::Intensity => {
                config.intensity = adjust(i32::from(config.intensity), 5, 0, 100) as u8
            }
            Self::Fps => config.fps = step(config.fps, direction),
            Self::Audio => config.audio = !config.audio,
            Self::Sensitivity => {
                config.sensitivity = adjust(i32::from(config.sensitivity), 5, 25, 250) as u8
            }
            Self::Spectrum => config.spectrum = step(config.spectrum, direction),
            Self::SpectrumColor => config.spectrum_color = step(config.spectrum_color, direction),
            Self::SpectrumPalette => {
                config.spectrum_palette = step(config.spectrum_palette, direction)
            }
            Self::Dimension => config.dimension = step(config.dimension, direction),
            Self::Record => config.record = step(config.record, direction),
            Self::World => config.world = step(config.world, direction),
            Self::Cycle => config.cycle = !config.cycle,
            Self::Interval => {
                config.cycle_seconds = adjust(i32::from(config.cycle_seconds), 5, 5, 3600) as u16
            }
            Self::VariantCycle => config.variant_cycle = !config.variant_cycle,
            Self::VariantInterval => {
                config.variant_seconds = adjust(i32::from(config.variant_seconds), 2, 2, 600) as u16
            }
            Self::Showcase => config.showcase = !config.showcase,
            Self::Shuffle => config.shuffle = !config.shuffle,
            Self::Hud => config.hud = !config.hud,
            Self::Weather => config.weather = !config.weather,
            Self::WeatherUnit => config.weather_unit = step(config.weather_unit, direction),
            Self::Battery => config.battery = !config.battery,
            Self::Clock => config.clock = !config.clock,
            Self::ClockStyle => config.clock_style = step(config.clock_style, direction),
            Self::ClockFormat => config.clock_format = step(config.clock_format, direction),
            Self::ClockSeconds => config.clock_seconds = !config.clock_seconds,
            Self::DateStyle => config.date_style = step(config.date_style, direction),
            Self::InformationLayout => {
                config.information_layout = step(config.information_layout, direction)
            }
            Self::ShowFps => config.show_fps = !config.show_fps,
            Self::Mouse => config.mouse = !config.mouse,
            Self::Exit => config.exit_on_input = !config.exit_on_input,
            Self::Ascii => config.ascii = !config.ascii,
            Self::Title
            | Self::Subtitle
            | Self::Secondary
            | Self::Restore
            | Self::WeatherLocation => {}
        }
    }

    fn text(self, config: &mut Config) -> Option<&mut String> {
        match self {
            Self::Title => Some(&mut config.identity.text),
            Self::Subtitle => Some(&mut config.identity.subtitle),
            Self::Secondary => Some(&mut config.identity.secondary),
            Self::WeatherLocation => Some(&mut config.weather_location),
            _ => None,
        }
    }

    fn value(self, config: &Config, out: &mut String) {
        let on = |value| if value { "On" } else { "Off" };
        match self {
            Self::Scene => out.push_str(config.scene.name()),
            Self::Theme => out.push_str(config.theme.name()),
            Self::ExtendedPalettes => out.push_str(on(config.extended_palettes)),
            Self::Title => out.push_str(&config.identity.text),
            Self::Subtitle => out.push_str(&config.identity.subtitle),
            Self::Secondary => out.push_str(&config.identity.secondary),
            Self::Layout => display_choice(config.identity.layout, out),
            Self::Visible => out.push_str(on(config.identity.visible)),
            Self::Date => out.push_str(on(config.identity.date)),
            Self::Intensity => {
                let _ = write!(out, "{}%", config.intensity);
            }
            Self::Fps => out.push_str(match config.fps {
                FrameRate::Smooth => "60 FPS",
                FrameRate::Balanced => "30 FPS",
                FrameRate::Eco => "15 FPS",
                FrameRate::Adaptive => "Adaptive",
            }),
            Self::Audio => out.push_str(on(config.audio)),
            Self::Sensitivity => {
                let _ = write!(out, "{}%", config.sensitivity);
            }
            Self::Spectrum => display_choice(config.spectrum, out),
            Self::SpectrumColor => display_choice(config.spectrum_color, out),
            Self::SpectrumPalette => display_choice(config.spectrum_palette, out),
            Self::Dimension => display_choice(config.dimension, out),
            Self::Record => out.push_str(config.record.name()),
            Self::World => out.push_str(config.world.name()),
            Self::Cycle => out.push_str(on(config.cycle)),
            Self::Interval => {
                let _ = write!(out, "{} s", config.cycle_seconds);
            }
            Self::VariantCycle => out.push_str(on(config.variant_cycle)),
            Self::VariantInterval => {
                let _ = write!(out, "{} s", config.variant_seconds);
            }
            Self::Showcase => out.push_str(on(config.showcase)),
            Self::Shuffle => out.push_str(on(config.shuffle)),
            Self::Hud => out.push_str(on(config.hud)),
            Self::Clock => out.push_str(on(config.clock)),
            Self::ClockStyle => display_choice(config.clock_style, out),
            Self::ClockFormat => display_choice(config.clock_format, out),
            Self::ClockSeconds => out.push_str(on(config.clock_seconds)),
            Self::DateStyle => display_choice(config.date_style, out),
            Self::InformationLayout => display_choice(config.information_layout, out),
            Self::Weather => out.push_str(on(config.weather)),
            Self::WeatherLocation => out.push_str(&config.weather_location),
            Self::WeatherUnit => display_choice(config.weather_unit, out),
            Self::Battery => out.push_str(on(config.battery)),
            Self::ShowFps => out.push_str(on(config.show_fps)),
            Self::Mouse => out.push_str(on(config.mouse)),
            Self::Exit => out.push_str(on(config.exit_on_input)),
            Self::Ascii => out.push_str(on(config.ascii)),
            Self::Restore => out.push_str("Ctrl+R"),
        }
    }
}

fn display_choice(value: impl ValueEnum, out: &mut String) {
    if let Some(value) = value.to_possible_value() {
        out.push_str(value.get_name());
    }
}

pub enum SettingsAction {
    Continue,
    Save,
    Cancel,
    RetryAudio,
}

struct Edit {
    field: Field,
    original: String,
    cursor: usize,
}

pub struct Settings {
    original: Config,
    cursor: usize,
    edit: Option<Edit>,
    pub preview: bool,
    reset: bool,
    confirm_reset: bool,
    pub message: Option<String>,
    scratch: String,
}

impl Settings {
    pub fn new(config: &Config) -> Self {
        Self {
            original: config.clone(),
            cursor: 0,
            edit: None,
            preview: false,
            reset: false,
            confirm_reset: false,
            message: None,
            scratch: String::with_capacity(160),
        }
    }

    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }

    pub fn cancel(self) -> Config {
        self.original
    }

    pub fn merged(&self, current: &Config, saved: &Config) -> Config {
        if self.reset {
            return current.clone();
        }
        // Only changes made inside this panel belong in persistent preferences.
        let mut result = saved.clone();
        macro_rules! changed {
            ($($name:ident $(.$field:ident)?),+ $(,)?) => {
                $(if current.$name$(.$field)? != self.original.$name$(.$field)? {
                    result.$name$(.$field)? = current.$name$(.$field)?;
                })+
            };
        }
        if current.identity.text != self.original.identity.text {
            result.identity.text.clone_from(&current.identity.text);
        }
        if current.identity.subtitle != self.original.identity.subtitle {
            result
                .identity
                .subtitle
                .clone_from(&current.identity.subtitle);
        }
        if current.identity.secondary != self.original.identity.secondary {
            result
                .identity
                .secondary
                .clone_from(&current.identity.secondary);
        }
        if current.weather_location != self.original.weather_location {
            result
                .weather_location
                .clone_from(&current.weather_location);
        }
        changed!(
            scene,
            theme,
            extended_palettes,
            identity.layout,
            identity.visible,
            identity.date,
            intensity,
            fps,
            audio,
            audio_setup,
            sensitivity,
            spectrum,
            spectrum_color,
            spectrum_palette,
            dimension,
            record,
            world,
            cycle,
            cycle_seconds,
            variant_cycle,
            variant_seconds,
            showcase,
            shuffle,
            hud,
            show_fps,
            clock,
            clock_style,
            clock_format,
            clock_seconds,
            date_style,
            information_layout,
            weather,
            weather_unit,
            battery,
            mouse,
            exit_on_input,
            ascii
        );
        result
    }

    pub fn paste(&mut self, config: &mut Config, input: &str) {
        if let Some(edit) = &mut self.edit {
            let text = edit.field.text(config).expect("text field");
            let remaining = TEXT_LIMIT.saturating_sub(text.chars().count());
            for ch in input.chars().filter(|c| safe_char(*c)).take(remaining) {
                text.insert(edit.cursor, ch);
                edit.cursor += ch.len_utf8();
            }
        }
    }

    pub fn key(&mut self, config: &mut Config, key: KeyEvent) -> SettingsAction {
        use KeyCode::*;
        if self.confirm_reset {
            match key.code {
                Char('y' | 'Y')
                    if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT =>
                {
                    *config = Config::default();
                    self.reset = true;
                    self.confirm_reset = false;
                    self.message = Some("Defaults loaded. Ctrl+S to save or Esc to cancel".into());
                }
                Esc | Char('n' | 'N') => {
                    self.confirm_reset = false;
                    self.message = None;
                }
                _ => {}
            }
            return SettingsAction::Continue;
        }
        if matches!(key.code, Char('s' | 'S')) && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.edit = None;
            return SettingsAction::Save;
        }

        if let Some(edit) = &mut self.edit {
            let text = edit.field.text(config).expect("text field");
            let before = || {
                text[..edit.cursor]
                    .char_indices()
                    .next_back()
                    .map_or(0, |(index, _)| index)
            };
            let after = || {
                text[edit.cursor..]
                    .chars()
                    .next()
                    .map_or(edit.cursor, |ch| edit.cursor + ch.len_utf8())
            };
            match key.code {
                Esc => {
                    text.clone_from(&edit.original);
                    self.edit = None;
                }
                Enter => self.edit = None,
                Left => edit.cursor = before(),
                Right => edit.cursor = after(),
                Home => edit.cursor = 0,
                End => edit.cursor = text.len(),
                Backspace if edit.cursor > 0 => {
                    let start = before();
                    text.drain(start..edit.cursor);
                    edit.cursor = start;
                }
                Delete if edit.cursor < text.len() => {
                    let end = after();
                    text.drain(edit.cursor..end);
                }
                Char(ch)
                    if safe_char(ch)
                        && text.chars().count() < TEXT_LIMIT
                        && !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    text.insert(edit.cursor, ch);
                    edit.cursor += ch.len_utf8();
                }
                _ => {}
            }
            return SettingsAction::Continue;
        }

        if matches!(key.code, Char('r' | 'R')) && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.confirm_reset = true;
            self.preview = false;
            self.message = Some("Restore factory settings? Y confirm / N cancel".into());
            return SettingsAction::Continue;
        }
        if matches!(key.code, Char('a' | 'A')) && key.modifiers.contains(KeyModifiers::CONTROL) {
            config.audio = true;
            config.audio_setup = true;
            return SettingsAction::RetryAudio;
        }
        if key.code == Esc {
            return SettingsAction::Cancel;
        }
        if key.code == Tab {
            self.preview = !self.preview;
            return SettingsAction::Continue;
        }
        if self.preview {
            return SettingsAction::Continue;
        }
        let current = FIELDS[self.cursor];
        match key.code {
            Up => self.cursor = self.cursor.saturating_sub(1),
            Down => self.cursor = (self.cursor + 1).min(FIELDS.len() - 1),
            PageUp => self.cursor = self.cursor.saturating_sub(8),
            PageDown => self.cursor = (self.cursor + 8).min(FIELDS.len() - 1),
            Home => self.cursor = 0,
            End => self.cursor = FIELDS.len() - 1,
            Left => current.change(config, -1),
            Right | Enter => {
                if let Some(text) = current.text(config) {
                    if key.code == Enter {
                        self.edit = Some(Edit {
                            field: current,
                            original: text.clone(),
                            cursor: text.len(),
                        });
                    }
                } else {
                    current.change(config, 1);
                }
            }
            _ => {}
        }
        SettingsAction::Continue
    }

    pub fn draw(&mut self, frame: &mut Frame, config: &Config, audio_status: &str) {
        if self.preview {
            return;
        }
        let w = frame.w.min(64);
        let h = frame.h.min(FIELDS.len() as i32 + 7);
        let x = (frame.w - w) / 2;
        let y = (frame.h - h) / 2;
        let padding = i32::from(w >= 12) * 2;
        let width = w - 2 * padding;
        let x = x + padding;
        let y = y + i32::from(h >= 6);
        let ink = shade(4, 0.91);
        let accent = shade(0, 0.78);
        let dim = shade(1, 0.46);
        frame.erase(x - padding, (frame.h - h) / 2, w, h);
        if h <= 3 {
            frame.text(
                x,
                y,
                FIELDS[self.cursor].title(),
                width,
                accent,
                config.ascii,
            );
            self.scratch.clear();
            FIELDS[self.cursor].value(config, &mut self.scratch);
            frame.text(x, y + 1, &self.scratch, width, ink, config.ascii);
            if h == 3 {
                frame.text(x, y + 2, "^S Save / Esc Cancel", width, dim, config.ascii);
            }
            return;
        }

        frame.text(x, y, "NULL / SETTINGS", width, accent, config.ascii);
        if width >= 38 {
            frame.text(
                x + 20,
                y,
                FIELDS[self.cursor].section(),
                width - 20,
                dim,
                config.ascii,
            );
        }
        let reserved = if h >= 8 { 6 } else { 3 };
        let rows = (h - reserved).max(1) as usize;
        let end = FIELDS.len();
        let start = self
            .cursor
            .saturating_sub(rows - 1)
            .min(end.saturating_sub(rows));
        let range: Range<usize> = start..(start + rows).min(end);
        let left_column = if width >= 43 { 25 } else { (width / 2).max(1) };
        for index in range {
            let row = y + 1 + i32::from(h >= 8) + (index - start) as i32;
            let field = FIELDS[index];
            let current = self.cursor == index;
            let marker = i32::from(width >= 12) * 2;
            if marker > 0 && current {
                frame.put(x, row, '>', accent);
            }
            frame.text(
                x + marker,
                row,
                field.title(),
                left_column - marker - 1,
                if current { accent } else { dim },
                config.ascii,
            );
            self.scratch.clear();
            field.value(config, &mut self.scratch);
            if matches!(field, Field::Audio) && config.audio {
                self.scratch.push_str(" / ");
                self.scratch.push_str(audio_status);
            }
            if current && let Some(edit) = &self.edit {
                self.scratch.insert(edit.cursor, '|');
                let before = self.scratch[..edit.cursor].chars().count();
                let skip = before.saturating_sub((width - left_column - 2).max(0) as usize);
                if skip > 0
                    && let Some((start, _)) = self.scratch.char_indices().nth(skip)
                {
                    self.scratch.drain(..start);
                }
            }
            frame.text(
                x + left_column,
                row,
                &self.scratch,
                width - left_column,
                if current { ink } else { shade(4, 0.65) },
                config.ascii,
            );
        }

        let footer = (frame.h - h) / 2 + h - 2;
        if h >= 8 {
            let hint = if self.editing() {
                "Enter Accept text  /  Esc Undo text"
            } else if matches!(FIELDS[self.cursor], Field::Weather | Field::WeatherLocation) {
                "Ctrl+S enables Open-Meteo requests for this location"
            } else if matches!(
                FIELDS[self.cursor],
                Field::Spectrum | Field::Dimension | Field::Record | Field::World
            ) {
                "In the scene, V next variant / Shift+V previous"
            } else if matches!(FIELDS[self.cursor], Field::Audio) {
                "Ctrl+A Try system audio / Ctrl+S keep setup"
            } else {
                "Arrows Adjust / Enter Edit / Tab Preview / ^R Defaults"
            };
            frame.text(
                x,
                footer - 1,
                self.message.as_deref().unwrap_or(hint),
                width,
                dim,
                config.ascii,
            );
        }
        frame.text(
            x,
            footer,
            "Ctrl+S Save  /  Esc Cancel",
            width,
            accent,
            config.ascii,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Mode, Palette};

    #[test]
    fn save_only_keeps_edits_made_in_settings() {
        let saved = Config::default();
        let mut current = Config {
            scene: Mode::Rain,
            theme: Palette::Purple,
            audio: false,
            ..saved.clone()
        };
        current.identity.text = "SESSION".into();
        let panel = Settings::new(&current);
        current.identity.subtitle = "NEW SUBTITLE".into();
        current.intensity = 65;
        let merged = panel.merged(&current, &saved);
        assert_eq!(merged.scene, saved.scene);
        assert_eq!(merged.theme, saved.theme);
        assert_eq!(merged.identity.text, saved.identity.text);
        assert!(merged.audio);
        assert_eq!(merged.identity.subtitle, "NEW SUBTITLE");
        assert_eq!(merged.intensity, 65);
    }

    #[test]
    fn reset_requires_a_shortcut_and_confirmation_and_can_be_cancelled() {
        let saved = Config {
            theme: Palette::Purple,
            cycle: false,
            ..Config::default()
        };
        let mut pending = saved.clone();
        let mut panel = Settings::new(&pending);
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let ctrl = |ch| KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
        panel.key(&mut pending, key(KeyCode::End));
        panel.key(&mut pending, key(KeyCode::Enter));
        assert_eq!(pending, saved);
        panel.key(&mut pending, ctrl('r'));
        panel.key(&mut pending, key(KeyCode::Enter));
        assert_eq!(pending, saved);
        panel.key(&mut pending, key(KeyCode::Char('y')));
        assert_eq!(pending, Config::default());
        assert!(matches!(
            panel.key(&mut pending, ctrl('s')),
            SettingsAction::Save
        ));
        assert_eq!(panel.merged(&pending, &saved), Config::default());
        assert_eq!(panel.cancel(), saved);
    }

    #[test]
    fn text_edit_handles_multibyte_characters_and_cancel() {
        let mut config = Config::default();
        let mut settings = Settings::new(&config);
        settings.cursor = 2;
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        settings.key(&mut config, key(KeyCode::Enter));
        settings.paste(&mut config, "é\x1b\nΩ");
        assert_eq!(config.identity.text, "NULLéΩ");
        settings.key(&mut config, key(KeyCode::Left));
        settings.key(&mut config, key(KeyCode::Backspace));
        assert_eq!(config.identity.text, "NULLΩ");
        settings.key(&mut config, key(KeyCode::Esc));
        assert_eq!(config.identity.text, "NULL");
    }
}
