mod rain;
mod spectrum;

use crate::{
    config::{Config, Mode},
    terminal::Frame,
};
use rain::Rain;
use spectrum::Spectrum;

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
}

pub struct Scenes {
    rain: Rain,
    spectrum: Spectrum,
}

impl Scenes {
    pub fn new(seed: u32) -> Self {
        Self {
            rain: Rain::new(seed),
            spectrum: Spectrum::default(),
        }
    }

    pub fn draw(&mut self, frame: &mut Frame, ctx: &SceneFrame<'_>) {
        match ctx.config.scene {
            Mode::Identity => self.rain.draw(frame, ctx, true),
            Mode::Spectrum => self.spectrum.draw(frame, ctx),
            _ => self.rain.draw(frame, ctx, false),
        }
    }
}
