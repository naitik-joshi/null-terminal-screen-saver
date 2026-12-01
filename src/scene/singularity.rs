//! Projected emissivity of a tilted accretion disk and its bent far side.
use super::SceneFrame;
use crate::{
    terminal::Frame,
    theme::{INK, shade},
};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
struct Light {
    flux: f32,
    orbit: (f32, f32),
    shadow: bool,
}

impl Light {
    fn sample(x: f32, y: f32, tilt: f32) -> Self {
        let shadow = x * x + y * y < 1.0;
        // Two images of the far side: an extended arch above the shadow
        // and a foreshortened, fainter one below its foreground rim.
        let v = if y < 0.0 { y / 1.12 } else { y / 0.88 };
        let lens = x.hypot(v);
        let side = (0.94 - x * 0.32).clamp(0.39, 1.53);
        let mut flux = 0.0;
        let mut phase = 0.0;
        if (0.99..1.52).contains(&lens) {
            let d = lens - 1.0;
            let angle = x.atan2(-v);
            let limb = (-((d - 0.057) * 19.0).powi(2)).exp();
            let crown = (-((d - 0.18) * 7.0).powi(2)).exp();
            let filaments = (d * 90.0 + (angle * 4.0).sin()).cos();
            flux = side
                * (limb * 0.96 + crown * (0.31 + 0.17 * filaments))
                * if y < 0.0 { 1.0 } else { 0.26 };
            phase = angle * 3.0 + d * 32.0;
        }
        // Seen almost edge-on, the near disk is a sheet of shearing light.
        // Its far side is visible above the shadow as the lensed crown.
        let reach = x.abs() / 3.9;
        if reach < 1.0 {
            let spine = 0.17 + 0.07 * (1.0 - x * x * 0.16) + 0.05 * (x * 1.7).sin();
            let thickness = (0.075 + tilt * 0.38) * (1.0 + 0.35 * reach);
            let height = (y - spine) / thickness;
            let taper = (1.0 - reach * reach).powf(1.25);
            let phase_disk = x * 5.6 + height * 4.1 + (x * 2.8).sin() * 0.8;
            let sheet = (-height * height * 0.95).exp() * 1.03
                + (-height * height * 0.21).exp() * (0.18 + 0.10 * (height * 9.0 + x * 1.9).cos());
            let disk = side * sheet * taper;
            if disk > flux {
                flux = disk;
                phase = phase_disk;
            }
        }
        let (s, c) = phase.sin_cos();
        Self {
            flux,
            orbit: (s * flux, c * flux),
            shadow,
        }
    }

    fn ink(self, spin: (f32, f32), strength: f32) -> u8 {
        let wave = self.orbit.0 * spin.1 - self.orbit.1 * spin.0;
        let glow = self.flux * (0.92 + strength * 0.24) + wave * (0.19 + strength * 0.13);
        if glow < 0.045 {
            return INK;
        }
        let lane = if glow > 0.86 {
            4
        } else if glow > 0.49 {
            0
        } else if glow > 0.23 {
            2
        } else {
            1
        };
        shade(lane, glow)
    }
}

#[derive(Default)]
pub(super) struct Singularity {
    view: (i32, i32, i32, i32),
    tiles: Vec<(i32, i32, [Light; 2])>,
    angle: f32,
}

impl Singularity {
    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>, camera: (f32, f32)) {
        // Reproject only on resize or a visible camera change. Moving material
        // then costs two dot products per tile, with one shared phase per frame.
        let key = (
            f.w,
            f.h,
            (camera.0 * 48.0).round() as i32,
            (camera.1 * 48.0).round() as i32,
        );
        if key != self.view {
            self.view = key;
            self.tiles.clear();
            let radius = (f.h as f32 * 0.239).min(f.w as f32 * 0.073).max(0.5);
            let cx = f.w as f32 * 0.5;
            let cy = f.h as f32 * 0.52;
            let slope = -0.056 + key.2 as f32 * 0.002;
            let tilt = 0.155 + key.3 as f32 * 0.0025;
            for row in 0..f.h {
                for col in 0..f.w {
                    let x = (col as f32 - cx) / (radius * 1.94);
                    let pixel = |offset: f32| {
                        Light::sample(x, (row as f32 + offset - cy) / radius - x * slope, tilt)
                    };
                    let pair = [pixel(-0.25), pixel(0.25)];
                    if pair.iter().any(|p| p.flux > 0.025 || p.shadow) {
                        self.tiles.push((col, row, pair));
                    }
                }
            }
        }
        let strength = ctx.audio.bass.sqrt() * 0.59 + ctx.audio.beat * 0.41;
        self.angle = (self.angle + ctx.dt * (1.05 + strength * 1.3)) % TAU;
        let spin = self.angle.sin_cos();
        for &(x, y, [up, down]) in &self.tiles {
            let (a, b) = (up.ink(spin, strength), down.ink(spin, strength));
            if a == INK && b == INK && !(up.shadow || down.shadow) {
                continue;
            }
            if ctx.config.ascii {
                let ink = if a != INK { a } else { b };
                let ch = if ink == INK {
                    ' '
                } else {
                    b".,:;+=oxO#%@"[((ink - 1) % 12) as usize] as char
                };
                f.put(x, y, ch, ink);
            } else {
                f.halves(x, y, a, b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_separates_the_upper_arc_from_the_edge_on_disk() {
        let sample = |x, y| Light::sample(x, y, 0.16);
        assert!(sample(0.0, -0.45).shadow && sample(0.0, -0.45).flux < 0.02);
        assert!(sample(0.0, -1.18).flux > 0.65);
        assert!(sample(-1.7, 0.21).flux > 0.5);
        assert!(sample(-1.7, 0.8).flux < 0.04);
    }
}
