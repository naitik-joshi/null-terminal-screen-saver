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
    Cycle,
    Interval,
    Shuffle,
    Hud,
    Clock,
    Mouse,
    Exit,
    Ascii,
    Restore,
}

const FIELDS: [Field; 22] = [
    Field::Scene,
    Field::Theme,
    Field::Title,
    Field::Subtitle,
    Field::Secondary,
    Field::Layout,
    Field::Visible,
    Field::Date,
    Field::Intensity,
    Field::Fps,
    Field::Audio,
    Field::Sensitivity,
    Field::Spectrum,
    Field::Cycle,
    Field::Interval,
    Field::Shuffle,
    Field::Hud,
    Field::Clock,
    Field::Mouse,
    Field::Exit,
    Field::Ascii,
    Field::Restore,
];

impl Field {
    fn title(self) -> &'static str {
        match self {
            Self::Scene => "Default scene",
            Self::Theme => "Palette",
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
            Self::Cycle => "Cycle scenes",
            Self::Interval => "Cycle interval",
            Self::Shuffle => "Random startup",
            Self::Hud => "Show HUD",
            Self::Clock => "Show clock",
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
            Self::Theme => config.theme = step(config.theme, direction),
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
            Self::Cycle => config.cycle = !config.cycle,
            Self::Interval => {
                config.cycle_seconds = adjust(i32::from(config.cycle_seconds), 5, 5, 3600) as u16
            }
            Self::Shuffle => config.shuffle = !config.shuffle,
            Self::Hud => config.hud = !config.hud,
            Self::Clock => config.clock = !config.clock,
            Self::Mouse => config.mouse = !config.mouse,
            Self::Exit => config.exit_on_input = !config.exit_on_input,
            Self::Ascii => config.ascii = !config.ascii,
            Self::Title | Self::Subtitle | Self::Secondary | Self::Restore => {}
        }
    }

    fn text(self, config: &mut Config) -> Option<&mut String> {
        match self {
            Self::Title => Some(&mut config.identity.text),
            Self::Subtitle => Some(&mut config.identity.subtitle),
            Self::Secondary => Some(&mut config.identity.secondary),
            _ => None,
        }
    }

    fn value(self, config: &Config, out: &mut String) {
        let on = |value| if value { "On" } else { "Off" };
        match self {
            Self::Scene => out.push_str(config.scene.name()),
            Self::Theme => display_choice(config.theme, out),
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
            Self::Cycle => out.push_str(on(config.cycle)),
            Self::Interval => {
                let _ = write!(out, "{} s", config.cycle_seconds);
            }
            Self::Shuffle => out.push_str(on(config.shuffle)),
            Self::Hud => out.push_str(on(config.hud)),
            Self::Clock => out.push_str(on(config.clock)),
            Self::Mouse => out.push_str(on(config.mouse)),
            Self::Exit => out.push_str(on(config.exit_on_input)),
            Self::Ascii => out.push_str(on(config.ascii)),
            Self::Restore => out.push_str("Enter"),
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
        changed!(
            scene,
            theme,
            identity.layout,
            identity.visible,
            identity.date,
            intensity,
            fps,
            audio,
            audio_setup,
            sensitivity,
            spectrum,
            cycle,
            cycle_seconds,
            shuffle,
            hud,
            clock,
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
                } else if matches!(current, Field::Restore) {
                    if key.code == Enter {
                        *config = Config::default();
                        self.reset = true;
                        self.message = Some("Defaults loaded for preview".into());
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
            } else {
                "Arrows Adjust  /  Enter Edit  /  Tab Preview"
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
