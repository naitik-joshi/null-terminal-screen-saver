use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use clap::{Parser, Subcommand, ValueEnum};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use unicode_width::UnicodeWidthChar;

macro_rules! choices {
    ($name:ident { $first:ident $(, $item:ident)* }) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { #[default] $first, $($item),* }
    };
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    #[default]
    Identity,
    Rain,
    Inferno,
    Dimension,
    Spectrum,
    Orbit,
    Galaxy,
    #[serde(alias = "hyperspace")]
    Singularity,
    Records,
    Worlds,
}

choices!(Palette {
    Acid,
    Matrix,
    Mono,
    Amber,
    Cyberpunk,
    Purple,
    Ice,
    Rgb,
    Mocha,
    Macchiato,
    Frappe,
    Latte,
    MochaDark,
    Ember,
    Glacier
});
impl Palette {
    pub const FLAGSHIP: [Self; 6] = [
        Self::Acid,
        Self::MochaDark,
        Self::Matrix,
        Self::Ember,
        Self::Glacier,
        Self::Mono,
    ];

    pub fn cycle(self, direction: isize, extended: bool) -> Self {
        if extended {
            return step(self, direction);
        }
        // A palette outside the flagship set enters the carousel at its near end.
        let Some(index) = Self::FLAGSHIP.iter().position(|&theme| theme == self) else {
            return if direction < 0 {
                Self::Mono
            } else {
                Self::Acid
            };
        };
        Self::FLAGSHIP[(index as isize + direction).rem_euclid(6) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Acid => "Acid",
            Self::Matrix => "Matrix",
            Self::Mono => "Mono",
            Self::Amber => "Amber",
            Self::Cyberpunk => "Cyberpunk",
            Self::Purple => "Purple",
            Self::Ice => "Ice",
            Self::Rgb => "RGB",
            Self::Mocha => "Mocha",
            Self::Macchiato => "Macchiato",
            Self::Frappe => "Frappé",
            Self::Latte => "Latte",
            Self::MochaDark => "Mocha Dark",
            Self::Ember => "Ember",
            Self::Glacier => "Glacier",
        }
    }
}

choices!(Layout {
    Auto,
    Center,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight
});
choices!(ClockStyle {
    Compact,
    Large,
    Flip,
    Analog,
    RetroDigital,
    Outline
});
choices!(WeatherUnit {
    Celsius,
    Fahrenheit
});
choices!(ClockFormat { Hour24, Hour12 });
choices!(DateStyle {
    Weekday,
    DayMonthYear,
    MonthDayYear
});
choices!(AudioInput {
    Auto,
    Pipewire,
    Pulse,
    Loopback
});
choices!(DimensionObject {
    Auto,
    Torus,
    Sphere,
    Cube
});
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpectrumStyle {
    #[default]
    #[serde(alias = "bars")]
    #[value(alias = "bars")]
    Mirror,
    Ribbon,
    #[serde(alias = "radial")]
    #[value(alias = "radial")]
    Halo,
    #[serde(alias = "waterfall")]
    #[value(alias = "waterfall")]
    Terrain,
}
choices!(Record {
    Prism,
    Vinyl,
    Mask,
    LateShow,
    Curtain
});
choices!(World {
    Leviathan,
    Liberty,
    Codec,
    Trigger,
    Fog
});
choices!(SpectrumColor {
    Global,
    Frequency,
    Amplitude,
    Single,
    Rainbow
});
choices!(SpectrumPalette {
    Global,
    Catppuccin,
    Cool,
    Warm,
    Mono
});
choices!(FrameRate {
    Smooth,
    Balanced,
    Eco,
    Adaptive
});

pub fn step<T: ValueEnum + Copy + PartialEq>(value: T, direction: isize) -> T {
    let values = T::value_variants();
    let index = values.iter().position(|entry| *entry == value).unwrap_or(0);
    values[(index as isize + direction).rem_euclid(values.len() as isize) as usize]
}

impl FrameRate {
    pub fn fps(self) -> u32 {
        match self {
            Self::Smooth | Self::Adaptive => 60,
            Self::Balanced => 30,
            Self::Eco => 15,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Identity {
    pub text: String,
    pub subtitle: String,
    pub secondary: String,
    pub layout: Layout,
    pub visible: bool,
    pub date: bool,
}

impl Default for Identity {
    fn default() -> Self {
        Self {
            text: "NULL".into(),
            subtitle: String::new(),
            secondary: String::new(),
            layout: Layout::Auto,
            visible: true,
            date: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub scene: Mode,
    pub theme: Palette,
    pub extended_palettes: bool,
    pub fps: FrameRate,
    pub audio: bool,
    pub audio_setup: bool,
    pub sensitivity: u8,
    pub audio_input: AudioInput,
    pub loopback_device: String,
    pub intensity: u8,
    pub cycle: bool,
    pub cycle_seconds: u16,
    pub variant_cycle: bool,
    pub variant_seconds: u16,
    pub showcase: bool,
    pub shuffle: bool,
    pub hud: bool,
    pub show_fps: bool,
    pub clock: bool,
    pub clock_style: ClockStyle,
    pub clock_format: ClockFormat,
    pub clock_seconds: bool,
    pub date_style: DateStyle,
    pub information_layout: Layout,
    pub battery: bool,
    pub weather: bool,
    pub weather_location: String,
    pub weather_unit: WeatherUnit,
    pub mouse: bool,
    pub exit_on_input: bool,
    pub ascii: bool,
    pub spectrum: SpectrumStyle,
    pub spectrum_color: SpectrumColor,
    pub spectrum_palette: SpectrumPalette,
    pub dimension: DimensionObject,
    pub record: Record,
    pub world: World,
    pub identity: Identity,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scene: Mode::Spectrum,
            theme: Palette::MochaDark,
            extended_palettes: false,
            fps: FrameRate::Smooth,
            audio: true,
            audio_setup: false,
            sensitivity: 100,
            audio_input: AudioInput::Auto,
            loopback_device: String::new(),
            intensity: 80,
            cycle: true,
            cycle_seconds: 45,
            variant_cycle: true,
            variant_seconds: 20,
            showcase: true,
            shuffle: false,
            hud: false,
            show_fps: true,
            clock: true,
            clock_style: ClockStyle::Large,
            clock_format: ClockFormat::Hour12,
            clock_seconds: true,
            date_style: DateStyle::Weekday,
            information_layout: Layout::Auto,
            battery: false,
            weather: false,
            weather_location: String::new(),
            weather_unit: WeatherUnit::Celsius,
            mouse: true,
            exit_on_input: false,
            ascii: false,
            spectrum: SpectrumStyle::Ribbon,
            spectrum_color: SpectrumColor::Frequency,
            spectrum_palette: SpectrumPalette::Global,
            dimension: DimensionObject::Auto,
            record: Record::Prism,
            world: World::Leviathan,
            identity: Identity::default(),
        }
    }
}

/// Which picture is on screen. Changing any part of it plays a scene change.
pub type Stage = (Mode, SpectrumStyle, DimensionObject, Record, World);

pub const TEXT_LIMIT: usize = 72;

pub fn safe_char(ch: char) -> bool {
    !ch.is_control() && ch.width() == Some(1)
}

pub fn sanitize(text: &str) -> String {
    text.chars()
        .filter(|ch| safe_char(*ch))
        .take(TEXT_LIMIT)
        .collect()
}

impl Config {
    pub fn stage(&self) -> Stage {
        (
            self.scene,
            self.spectrum,
            self.dimension,
            self.record,
            self.world,
        )
    }

    fn normalized(mut self) -> Self {
        self.identity.text = sanitize(&self.identity.text);
        self.identity.subtitle = sanitize(&self.identity.subtitle);
        self.identity.secondary = sanitize(&self.identity.secondary);
        self.weather_location = sanitize(&self.weather_location);
        self.sensitivity = self.sensitivity.clamp(25, 250);
        self.intensity = self.intensity.min(100);
        self.cycle_seconds = self.cycle_seconds.clamp(5, 3600);
        self.variant_seconds = self.variant_seconds.clamp(2, 600);
        self
    }
}

pub struct Store {
    pub path: Option<PathBuf>,
    pub warning: Option<String>,
}

impl Store {
    pub fn load() -> (Self, Config) {
        let path = env::var_os("NULL_CONFIG")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                ProjectDirs::from("", "", "null").map(|dir| dir.config_dir().join("config.toml"))
            });
        let (config, warning) = match path.as_deref() {
            Some(path) => read(path),
            None => (Config::default(), Some("No configuration directory".into())),
        };
        (Self { path, warning }, config)
    }

    pub fn save(&mut self, config: &Config) -> io::Result<()> {
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| io::Error::other("No configuration directory"))?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let body = toml::to_string_pretty(config).map_err(io::Error::other)?;
        let mut pending = tempfile::NamedTempFile::new_in(parent)?;
        pending.write_all(body.as_bytes())?;
        pending.as_file().sync_all()?;

        // Check the current file too, in case it was edited after startup.
        match fs::read(path) {
            Ok(bytes) if parse(&bytes).is_err() => {
                let mut backup = tempfile::Builder::new()
                    .prefix("config.invalid-")
                    .suffix(".toml")
                    .tempfile_in(parent)?;
                backup.write_all(&bytes)?;
                backup.as_file().sync_all()?;
                backup.keep().map_err(|error| error.error)?;
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        pending.persist(path).map_err(|error| error.error)?;
        self.warning = None;
        Ok(())
    }
}

fn parse(bytes: &[u8]) -> Result<Config, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    toml::from_str::<Config>(text)
        .map(Config::normalized)
        .map_err(|e| e.to_string())
}

fn read(path: &Path) -> (Config, Option<String>) {
    match fs::read(path) {
        Ok(bytes) => match parse(&bytes) {
            Ok(config) => (config, None),
            Err(error) => (
                Config::default(),
                Some(format!(
                    "Invalid configuration: {}",
                    error.lines().next().unwrap_or("TOML error")
                )),
            ),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => (Config::default(), None),
        Err(error) => (
            Config::default(),
            Some(format!("Cannot read configuration: {error}")),
        ),
    }
}

#[derive(Parser)]
#[command(version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Launch>,
    /// Override the identity title for this session.
    #[arg(long, global = true)]
    text: Option<String>,
    /// Start with a random scene.
    #[arg(long, global = true)]
    pub shuffle: bool,
    /// Limit rendering to 15 FPS.
    #[arg(long, global = true, conflicts_with = "fps")]
    eco: bool,
    /// Select 15, 30, 60, or adaptive.
    #[arg(long, global = true, value_parser = ["15", "30", "60", "adaptive"])]
    fps: Option<String>,
    #[arg(long, global = true, value_enum)]
    theme: Option<Palette>,
    /// Select a Dimension object.
    #[arg(long, global = true, value_enum)]
    object: Option<DimensionObject>,
    /// Select a Spectrum visualization style.
    #[arg(long, global = true, value_enum)]
    style: Option<SpectrumStyle>,
    /// Choose how Spectrum assigns colors.
    #[arg(long, global = true, value_enum)]
    spectrum_color: Option<SpectrumColor>,
    /// Select optional Spectrum accents independently of the terminal theme.
    #[arg(long, global = true, value_enum)]
    spectrum_palette: Option<SpectrumPalette>,
    /// Run without starting the audio backend.
    #[arg(long, global = true)]
    no_audio: bool,
    /// Explicitly try system audio for this launch after granting macOS permission.
    #[arg(long, global = true, conflicts_with = "no_audio")]
    audio_setup: bool,
    /// Open the settings panel at startup.
    #[arg(long, global = true)]
    pub settings: bool,
    /// Show a clock using the chosen face for this session.
    #[arg(long, global = true, value_enum)]
    clock_style: Option<ClockStyle>,
    /// Force ASCII glyphs and basic terminal colours.
    #[arg(long, global = true)]
    ascii: bool,
}

#[derive(Clone, Copy, Subcommand)]
pub enum Launch {
    Identity,
    Rain,
    Spectrum,
    Dimension,
    Inferno,
    Orbit,
    Galaxy,
    #[command(alias = "hyperspace")]
    Singularity,
    /// Five pieces for records worth keeping.
    Records {
        /// Stay on one piece.
        #[arg(value_enum)]
        piece: Option<Record>,
    },
    /// Five places from games worth replaying.
    Worlds {
        /// Stay on one place.
        #[arg(value_enum)]
        piece: Option<World>,
    },
    /// Print terminal, configuration and audio information.
    Doctor,
}

impl Cli {
    pub fn has_scene(&self) -> bool {
        self.command.is_some() && !matches!(self.command, Some(Launch::Doctor))
    }

    pub fn variant_locked(&self, scene: Mode) -> bool {
        match scene {
            Mode::Dimension => self
                .object
                .is_some_and(|object| object != DimensionObject::Auto),
            Mode::Spectrum => self.style.is_some(),
            Mode::Records => matches!(self.command, Some(Launch::Records { piece: Some(_) })),
            Mode::Worlds => matches!(self.command, Some(Launch::Worlds { piece: Some(_) })),
            _ => false,
        }
    }

    pub fn apply(&self, mut config: Config) -> Config {
        config.scene = match self.command {
            Some(Launch::Identity) => Mode::Identity,
            Some(Launch::Rain) => Mode::Rain,
            Some(Launch::Spectrum) => Mode::Spectrum,
            Some(Launch::Dimension) => Mode::Dimension,
            Some(Launch::Inferno) => Mode::Inferno,
            Some(Launch::Orbit) => Mode::Orbit,
            Some(Launch::Galaxy) => Mode::Galaxy,
            Some(Launch::Singularity) => Mode::Singularity,
            Some(Launch::Records { piece }) => {
                config.record = piece.unwrap_or(config.record);
                Mode::Records
            }
            Some(Launch::Worlds { piece }) => {
                config.world = piece.unwrap_or(config.world);
                Mode::Worlds
            }
            _ => config.scene,
        };
        if let Some(text) = &self.text {
            config.identity.text = sanitize(text);
        }
        if let Some(theme) = self.theme {
            config.theme = theme;
        }
        if let Some(object) = self.object {
            config.dimension = object;
        }
        if let Some(style) = self.style {
            config.spectrum = style;
        }
        if let Some(color) = self.spectrum_color {
            config.spectrum_color = color;
        }
        if let Some(palette) = self.spectrum_palette {
            config.spectrum_palette = palette;
        }
        config.audio &= !self.no_audio;
        if self.audio_setup {
            config.audio = true;
            config.audio_setup = true;
        }
        if let Some(style) = self.clock_style {
            config.clock = true;
            config.clock_style = style;
        }
        config.ascii |= self.ascii;
        if self.eco {
            config.fps = FrameRate::Eco;
        }
        if let Some(fps) = self.fps.as_deref() {
            config.fps = match fps {
                "15" => FrameRate::Eco,
                "30" => FrameRate::Balanced,
                "adaptive" => FrameRate::Adaptive,
                _ => FrameRate::Smooth,
            };
        }
        config
    }
}

impl Mode {
    pub const COUNT: u32 = 10;

    pub fn name(self) -> &'static str {
        match self {
            Self::Identity => "Identity",
            Self::Rain => "Rain",
            Self::Spectrum => "Spectrum",
            Self::Dimension => "Dimension",
            Self::Inferno => "Inferno",
            Self::Orbit => "Orbit",
            Self::Galaxy => "Galaxy",
            Self::Singularity => "Singularity",
            Self::Records => "Records",
            Self::Worlds => "Worlds",
        }
    }
}

impl Record {
    pub fn name(self) -> &'static str {
        match self {
            Self::Prism => "Prism",
            Self::Vinyl => "Vinyl",
            Self::Mask => "Mask",
            Self::LateShow => "Late Show",
            Self::Curtain => "Curtain",
        }
    }
}

impl World {
    pub fn name(self) -> &'static str {
        match self {
            Self::Leviathan => "Leviathan",
            Self::Liberty => "Liberty",
            Self::Codec => "Codec",
            Self::Trigger => "Trigger",
            Self::Fog => "Fog",
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_tribute_can_be_opened_by_name_and_then_stays_put() {
        let cli = Cli::try_parse_from(["null", "records", "late-show"]).unwrap();
        let config = cli.apply(Config::default());
        assert_eq!(
            (config.scene, config.record),
            (Mode::Records, Record::LateShow)
        );
        assert!(cli.variant_locked(Mode::Records));
        let cli = Cli::try_parse_from(["null", "worlds"]).unwrap();
        assert_eq!(cli.apply(Config::default()).scene, Mode::Worlds);
        assert!(!cli.variant_locked(Mode::Worlds));
    }

    use super::*;

    #[test]
    fn partial_configuration_is_normalized() {
        let config =
            parse(b"theme = 'purple'\nintensity = 200\n[identity]\ntext = 'Station 7'").unwrap();
        assert_eq!(config.theme, Palette::Purple);
        assert_eq!(config.intensity, 100);
        assert_eq!(config.scene, Mode::Spectrum);
        assert_eq!(config.identity.text, "Station 7");
        assert!(config.identity.visible);
        assert_eq!(sanitize("A\u{1b}[31m\n\u{202e}B"), "A[31mB");
    }

    #[test]
    fn older_settings_keep_explicit_values_alongside_new_defaults() {
        let config = parse(b"theme = 'purple'\ncycle = false\ncycle_seconds = 45\nclock = true\nmouse = false\n[identity]\nsubtitle = 'STATION 7'").unwrap();
        assert_eq!(config.theme, Palette::Purple);
        assert!(!config.cycle && config.clock && !config.mouse);
        assert_eq!(config.cycle_seconds, 45);
        assert_eq!(config.identity.subtitle, "STATION 7");
        assert!(!config.weather && config.show_fps);
    }

    #[test]
    fn flagship_cycle_preserves_legacy_palette_identifiers() {
        assert_eq!(Palette::Acid.cycle(1, false), Palette::MochaDark);
        assert_eq!(Palette::Acid.cycle(-1, false), Palette::Mono);
        assert_eq!(Palette::Mocha.cycle(1, true), Palette::Macchiato);
        assert_eq!(parse(b"theme = 'mocha'").unwrap().theme, Palette::Mocha);
        assert_eq!(
            parse(b"scene = 'hyperspace'").unwrap().scene,
            Mode::Singularity
        );
    }

    #[test]
    fn old_spectrum_names_work_in_both_config_and_cli() {
        for (name, style) in [
            ("bars", SpectrumStyle::Mirror),
            ("radial", SpectrumStyle::Halo),
            ("waterfall", SpectrumStyle::Terrain),
        ] {
            assert_eq!(
                parse(format!("spectrum = '{name}'").as_bytes())
                    .unwrap()
                    .spectrum,
                style
            );
            let cli = Cli::try_parse_from(["null", "spectrum", "--style", name]).unwrap();
            assert_eq!(cli.apply(Config::default()).spectrum, style);
        }
    }

    #[test]
    fn save_preserves_malformed_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let broken = b"broken = [\n\xff";
        fs::write(&path, broken).unwrap();
        let mut store = Store {
            path: Some(path.clone()),
            warning: None,
        };
        let config = Config::default();
        store.save(&config).unwrap();
        assert_eq!(read(&path), (config, None));
        let backup = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .find(|f| {
                f.file_name()
                    .to_string_lossy()
                    .starts_with("config.invalid-")
            })
            .unwrap();
        assert_eq!(fs::read(backup.path()).unwrap(), broken);
    }

    #[test]
    fn cli_overrides_apply_to_session() {
        let cli = Cli::try_parse_from([
            "null",
            "rain",
            "--text",
            "SIGNAL",
            "--theme",
            "purple",
            "--fps",
            "30",
            "--no-audio",
        ])
        .unwrap();
        let saved = Config::default();
        let session = cli.apply(saved.clone());
        assert_eq!(
            (session.scene, session.theme, session.fps, session.audio),
            (Mode::Rain, Palette::Purple, FrameRate::Balanced, false)
        );
        assert_eq!(session.identity.text, "SIGNAL");
        assert_eq!(saved, Config::default());
    }
}
