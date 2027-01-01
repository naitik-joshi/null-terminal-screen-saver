//! Ten pieces for records and games worth loving. Each has its own palette and
//! one picture painted ahead of time, with a few living parts on top. They are
//! original drawings: no logos, no cover scans, no portraits and no lyrics.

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
            Self::World(World::Codec) => (Layout::BottomRight, Layout::BottomLeft),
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
