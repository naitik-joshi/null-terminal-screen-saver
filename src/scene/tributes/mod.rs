//! Ten pieces for records and games worth loving. Each has its own palette and
//! one picture painted ahead of time, with a few living parts on top. They are
//! original drawings: no logos, no cover art, no lyrics and no real faces.

mod codec;
mod curtain;
mod fog;
mod late_show;
mod leviathan;
mod liberty;
mod mask;
mod prism;
mod trigger;
mod vinyl;

use crate::{
    config::{Config, Layout, Mode, Record, World},
    terminal::Frame,
    theme::Scheme,
};

use super::SceneFrame;

/// Which tribute is on show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exhibit {
    Record(Record),
    World(World),
}

trait Piece {
    fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>);
}

impl Exhibit {
    pub fn of(config: &Config) -> Option<Self> {
        match config.scene {
            Mode::Records => Some(Self::Record(config.record)),
            Mode::Worlds => Some(Self::World(config.world)),
            _ => None,
        }
    }

    pub fn scheme(self) -> Scheme {
        match self {
            Self::Record(Record::Prism) => prism::scheme(),
            Self::Record(Record::Vinyl) => vinyl::scheme(),
            Self::Record(Record::Mask) => mask::scheme(),
            Self::Record(Record::LateShow) => late_show::scheme(),
            Self::Record(Record::Curtain) => curtain::scheme(),
            Self::World(World::Leviathan) => leviathan::scheme(),
            Self::World(World::Liberty) => liberty::scheme(),
            Self::World(World::Codec) => codec::scheme(),
            Self::World(World::Trigger) => trigger::scheme(),
            Self::World(World::Fog) => fog::scheme(),
        }
    }

    fn build(self) -> Box<dyn Piece> {
        let scheme = self.scheme();
        match self {
            Self::Record(Record::Prism) => Box::new(prism::Prism::new(&scheme)),
            Self::Record(Record::Vinyl) => Box::new(vinyl::Vinyl::new(&scheme)),
            Self::Record(Record::Mask) => Box::new(mask::Mask::new(&scheme)),
            Self::Record(Record::LateShow) => Box::new(late_show::LateShow::new(&scheme)),
            Self::Record(Record::Curtain) => Box::new(curtain::Curtain::new(&scheme)),
            Self::World(World::Leviathan) => Box::new(leviathan::Leviathan::new(&scheme)),
            Self::World(World::Liberty) => Box::new(liberty::Liberty::new(&scheme)),
            Self::World(World::Codec) => Box::new(codec::Codec::new(&scheme)),
            Self::World(World::Trigger) => Box::new(trigger::Trigger::new(&scheme)),
            Self::World(World::Fog) => Box::new(fog::Fog::new(&scheme)),
        }
    }

    /// Where the clock and the name sit without covering anything.
    pub fn seats(self) -> (Layout, Layout) {
        match self {
            Self::Record(Record::Vinyl) => (Layout::BottomRight, Layout::BottomLeft),
            Self::Record(Record::Curtain) => (Layout::BottomRight, Layout::BottomLeft),
            Self::World(World::Liberty | World::Trigger) => (Layout::TopLeft, Layout::BottomLeft),
            Self::World(World::Codec | World::Fog) => (Layout::BottomRight, Layout::BottomLeft),
            _ => (Layout::TopRight, Layout::BottomLeft),
        }
    }
}

#[derive(Default)]
pub struct Tributes {
    shown: Option<(Exhibit, Box<dyn Piece>)>,
}

impl Tributes {
    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let Some(wanted) = Exhibit::of(ctx.config) else {
            return;
        };
        // Only the piece on show is kept. The next one starts from scratch.
        if self
            .shown
            .as_ref()
            .is_none_or(|(shown, _)| *shown != wanted)
        {
            self.shown = Some((wanted, wanted.build()));
        }
        if let Some((_, piece)) = &mut self.shown {
            piece.draw(f, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{BANDS, Signal};
    use clap::ValueEnum;

    fn pieces() -> Vec<Config> {
        let stage = |scene| Config {
            scene,
            ..Config::default()
        };
        let records = Record::value_variants().iter().map(|&record| Config {
            record,
            ..stage(Mode::Records)
        });
        let worlds = World::value_variants().iter().map(|&world| Config {
            world,
            ..stage(Mode::Worlds)
        });
        records.chain(worlds).collect()
    }

    /// Two seconds of a piece, ending half a second after any click.
    fn play(config: &Config, size: (u16, u16), audio: Signal, click: bool) -> Frame {
        let mut tributes = Tributes::default();
        let mut frame = Frame::new(size.0, size.1);
        let middle = (frame.w / 2, frame.h / 2);
        for tick in 0..60 {
            frame.clear();
            tributes.draw(
                &mut frame,
                &SceneFrame {
                    dt: 1.0 / 30.0,
                    time: tick as f32 / 30.0,
                    config,
                    audio,
                    mouse: click.then_some(middle),
                    click: (click && tick == 45).then_some(middle),
                },
            );
        }
        frame
    }

    fn loud() -> Signal {
        Signal {
            bands: [0.7; BANDS],
            presence: 1.0,
            bass: 0.8,
            mids: 0.6,
            treble: 0.5,
            energy: 0.7,
            beat: 0.8,
        }
    }

    #[test]
    fn every_piece_fills_the_screen_and_answers_to_sound_and_clicks() {
        for config in pieces() {
            let name = Exhibit::of(&config);
            let size = (120, 34);
            let calm = play(&config, size, Signal::default(), false);
            assert!(calm.occupied() > 400, "{name:?} is nearly empty");
            let music = play(&config, size, loud(), false);
            assert!(!calm.same_cells(&music), "{name:?} ignored the music");
            let clicked = play(&config, size, Signal::default(), true);
            assert!(!calm.same_cells(&clicked), "{name:?} ignored a click");
        }
    }

    #[test]
    fn the_codec_writes_its_channel_when_figures_would_not_fit() {
        let config = Config {
            scene: Mode::Worlds,
            world: World::Codec,
            ..Config::default()
        };
        let written = |size| play(&config, size, Signal::default(), false).reads("140.85");
        assert!(written((119, 17)));
        assert!(!written((80, 24)) && !written((150, 40)));
    }

    #[test]
    fn every_piece_survives_any_window() {
        for config in pieces() {
            for size in [(1, 1), (2, 40), (200, 2), (14, 5), (260, 70)] {
                play(&config, size, loud(), true);
            }
        }
    }

    #[test]
    fn a_piece_repaints_for_a_new_size_and_starts_fresh_when_swapped() {
        let mut tributes = Tributes::default();
        for config in pieces() {
            for (w, h) in [(90, 26), (132, 40), (90, 26)] {
                let mut frame = Frame::new(w, h);
                tributes.draw(
                    &mut frame,
                    &SceneFrame {
                        dt: 0.016,
                        time: 1.0,
                        config: &config,
                        audio: Signal::default(),
                        mouse: None,
                        click: None,
                    },
                );
                assert!(
                    frame.occupied() > 200,
                    "{:?} at {w}x{h}",
                    Exhibit::of(&config)
                );
            }
            assert_eq!(
                tributes.shown.as_ref().map(|shown| shown.0),
                Exhibit::of(&config)
            );
        }
    }
}
