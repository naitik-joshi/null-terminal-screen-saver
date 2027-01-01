use clap::ValueEnum;

use crate::config::{Config, DimensionObject, Mode, Record, SpectrumStyle, World, step};

#[derive(Default)]
pub struct Cycle {
    main: f32,
    elapsed: [f32; 4],
    shown: usize,
}

impl Cycle {
    pub fn enter(&mut self) {
        self.main = 0.0;
        self.shown = 0;
    }

    pub fn tick(&mut self, config: &mut Config, dt: f32, locked: bool) -> bool {
        let mut variant_changed = false;
        let cycle = config.variant_cycle && !locked;
        let slot = variant_slot(config.scene);
        if cycle && let Some((index, _)) = slot {
            self.elapsed[index] += dt;
            let interval = f32::from(config.variant_seconds);
            if self.elapsed[index] >= interval {
                self.elapsed[index] %= interval;
                self.shown += 1;
                swap_variant(config, index, 1);
                variant_changed = true;
            }
        }
        if config.cycle {
            self.main += dt;
            if self.main >= f32::from(config.cycle_seconds)
                && (!config.showcase
                    || !cycle
                    || slot.is_none_or(|(_, length)| self.shown >= length))
            {
                self.enter();
                config.scene = step(config.scene, 1);
                return true;
            }
        }
        variant_changed
    }

    pub fn manual(&mut self, config: &mut Config, direction: isize) -> Option<&'static str> {
        let (index, _) = variant_slot(config.scene)?;
        self.elapsed[index] = 0.0;
        Some(swap_variant(config, index, direction))
    }
}

fn variant_slot(scene: Mode) -> Option<(usize, usize)> {
    match scene {
        Mode::Spectrum => Some((0, SpectrumStyle::value_variants().len())),
        Mode::Dimension => Some((1, 3)),
        Mode::Records => Some((2, Record::value_variants().len())),
        Mode::Worlds => Some((3, World::value_variants().len())),
        _ => None,
    }
}

fn swap_variant(config: &mut Config, slot: usize, direction: isize) -> &'static str {
    use crate::config::SpectrumStyle::*;
    use DimensionObject::*;
    if slot == 0 {
        config.spectrum = step(config.spectrum, direction);
        return match config.spectrum {
            Mirror => "Mirror",
            Halo => "Halo",
            Ribbon => "Ribbon",
            Terrain => "Terrain",
        };
    }
    if slot == 2 {
        config.record = step(config.record, direction);
        return config.record.name();
    }
    if slot == 3 {
        config.world = step(config.world, direction);
        return config.world.name();
    }
    let current = match config.dimension {
        Auto | Torus => 0,
        Sphere => 1,
        Cube => 2,
    };
    config.dimension = [Torus, Sphere, Cube][(current + direction).rem_euclid(3) as usize];
    match config.dimension {
        Auto | Torus => "Torus",
        Sphere => "Sphere",
        Cube => "Cube",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_continue_independently_and_remember_position() {
        let mut config = Config {
            scene: Mode::Spectrum,
            cycle: false,
            spectrum: SpectrumStyle::Mirror,
            variant_seconds: 10,
            ..Config::default()
        };
        let mut cycle = Cycle::default();
        assert!(cycle.tick(&mut config, 10.0, false));
        assert_eq!(config.spectrum, SpectrumStyle::Ribbon);
        config.scene = Mode::Dimension;
        cycle.enter();
        assert_eq!(cycle.manual(&mut config, -1), Some("Cube"));
        config.scene = Mode::Spectrum;
        cycle.enter();
        assert_eq!(cycle.manual(&mut config, 1), Some("Halo"));
        assert!(!cycle.tick(&mut config, 25.0, true));
    }

    #[test]
    fn showcase_waits_for_each_variant_and_main_cycle_can_run_alone() {
        let mut config = Config {
            scene: Mode::Dimension,
            cycle_seconds: 5,
            variant_seconds: 2,
            showcase: true,
            ..Config::default()
        };
        let mut cycle = Cycle::default();
        for _ in 0..2 {
            assert!(cycle.tick(&mut config, 2.0, false));
            assert_eq!(config.scene, Mode::Dimension);
        }
        assert!(cycle.tick(&mut config, 2.0, false));
        assert_eq!(config.scene, Mode::Spectrum);
        config.variant_cycle = false;
        assert!(cycle.tick(&mut config, 5.0, false));
        assert_eq!(config.scene, Mode::Orbit);
    }
}
