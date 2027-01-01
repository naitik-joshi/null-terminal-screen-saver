mod cosmic;
mod dimension;
mod galaxy;
mod inferno;
mod rain;
mod singularity;
mod spectrum;
mod tributes;

use crate::{
    config::{Config, Mode, Palette},
    terminal::Frame,
    theme::{Scheme, scheme, spectrum_accents},
};
use cosmic::Cosmos;
use dimension::Dimension;
use inferno::Inferno;
use rain::Rain;
use spectrum::Spectrum;
pub use tributes::Exhibit;
use tributes::Tributes;

use crate::audio::Signal;

pub fn hash(mut key: u32) -> u32 {
    key ^= key >> 16;
    key = key.wrapping_mul(0x7feb_352d);
    key ^= key >> 15;
    key = key.wrapping_mul(0x846c_a68b);
    key ^ (key >> 16)
}

pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        hash(self.0)
    }

    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
}

pub struct SceneFrame<'a> {
    pub dt: f32,
    pub time: f32,
    pub config: &'a Config,
    pub audio: Signal,
    pub mouse: Option<(i32, i32)>,
    /// Set for the single frame after a button press.
    pub click: Option<(i32, i32)>,
}

/// Everything that decides which colours are on screen.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    scene: Mode,
    palette: Palette,
    accents: Option<Palette>,
    exhibit: Option<Exhibit>,
}

impl Look {
    pub fn of(config: &Config) -> Self {
        Self {
            scene: config.scene,
            palette: config.theme,
            accents: (config.scene == Mode::Spectrum)
                .then(|| spectrum_accents(config.spectrum_color, config.spectrum_palette))
                .flatten(),
            exhibit: Exhibit::of(config),
        }
    }

    pub fn scheme(&self) -> Scheme {
        self.exhibit.map_or_else(
            || scheme(self.palette, self.scene, self.accents),
            Exhibit::scheme,
        )
    }
}

pub struct Scenes {
    rain: Rain,
    spectrum: Spectrum,
    dimension: Dimension,
    inferno: Inferno,
    cosmos: Cosmos,
    tributes: Tributes,
}

impl Scenes {
    pub fn new(seed: u32) -> Self {
        Self {
            rain: Rain::new(seed),
            spectrum: Spectrum::default(),
            dimension: Dimension::default(),
            inferno: Inferno::new(seed ^ 0xa1e7_96b3),
            cosmos: Cosmos::new(seed ^ 0x4714_869a),
            tributes: Tributes::default(),
        }
    }

    pub fn draw(&mut self, frame: &mut Frame, ctx: &SceneFrame<'_>) {
        match ctx.config.scene {
            Mode::Identity => {}
            Mode::Spectrum => self.spectrum.draw(frame, ctx),
            Mode::Rain => self.rain.draw(frame, ctx),
            Mode::Dimension => self.dimension.draw(frame, ctx),
            Mode::Inferno => self.inferno.draw(frame, ctx),
            Mode::Orbit => self.cosmos.orbit(frame, ctx),
            Mode::Galaxy => self.cosmos.galaxy(frame, ctx),
            Mode::Singularity => self.cosmos.singularity(frame, ctx),
            Mode::Records | Mode::Worlds => self.tributes.draw(frame, ctx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Palette, SpectrumStyle, step},
        identity::Typography,
    };
    use clap::ValueEnum;

    #[test]
    fn audio_changes_the_output_of_each_scene() {
        let active = Signal {
            bands: std::array::from_fn(|index| {
                let last = crate::audio::BANDS - 1;
                ((last - index) as f32 / last as f32).powi(2)
            }),
            presence: 1.0,
            bass: 0.70,
            mids: 0.38,
            treble: 0.22,
            energy: 0.76,
            beat: 0.75,
        };
        for &theme in Palette::value_variants() {
            for index in 0..Mode::COUNT as isize {
                let mode = step(Mode::Identity, index);
                // Tributes bring their own palettes and have their own tests.
                if matches!(mode, Mode::Records | Mode::Worlds) {
                    continue;
                }
                let config = Config {
                    scene: mode,
                    theme,
                    ..Config::default()
                };
                let render = |audio: Signal| {
                    let mut scene = Scenes::new(207);
                    let mut typography = Typography::default();
                    let mut frame = Frame::new(102, 32);
                    for tick in 0..40 {
                        let time = tick as f32 / 30.0;
                        frame.clear();
                        let context = SceneFrame {
                            dt: 1.0 / 30.0,
                            time,
                            config: &config,
                            audio,
                            mouse: None,
                            click: None,
                        };
                        scene.draw(&mut frame, &context);
                        typography.draw(&mut frame, &context);
                    }
                    frame
                };
                assert!(
                    !render(Signal::default()).same_cells(&render(active)),
                    "{mode:?} ignored audio in {theme:?}"
                );
            }
        }
    }

    #[test]
    fn scenes_survive_resizes_and_draw_both_with_and_without_audio() {
        let mut scenes = Scenes::new(82);
        let mut typography = Typography::default();
        let mut frame = Frame::new(1, 1);
        let reactive = Signal {
            bands: [0.48; crate::audio::BANDS],
            presence: 0.9,
            bass: 0.6,
            mids: 0.4,
            treble: 0.3,
            energy: 0.4,
            beat: 0.5,
        };
        for index in 0..Mode::COUNT as isize {
            let mut config = Config {
                scene: step(Mode::Identity, index),
                ..Config::default()
            };
            for (style, (w, h)) in [
                (SpectrumStyle::Ribbon, (1, 1)),
                (SpectrumStyle::Halo, (88, 25)),
                (SpectrumStyle::Mirror, (14, 4)),
                (SpectrumStyle::Terrain, (180, 49)),
            ] {
                config.spectrum = style;
                frame.resize(w, h);
                for (i, audio) in [Signal::default(), reactive].into_iter().enumerate() {
                    frame.clear();
                    let context = SceneFrame {
                        dt: 1.0 / 30.0,
                        time: i as f32 * 0.5,
                        config: &config,
                        audio,
                        mouse: Some((1, 1)),
                        click: None,
                    };
                    scenes.draw(&mut frame, &context);
                    typography.draw(&mut frame, &context);
                    if w >= 88 {
                        assert!(
                            frame.occupied() > 50,
                            "scene {:?} / {style:?}",
                            config.scene
                        );
                    }
                }
            }
        }
    }
}
