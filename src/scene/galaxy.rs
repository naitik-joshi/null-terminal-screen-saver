//! A rotating emissive disk. Expensive spiral and dust calculations are baked
//! once in face-on coordinates; the camera samples that texture at half rows.
use super::{SceneFrame, hash};
use crate::{
    terminal::Frame,
    theme::{INK, light_of, shade},
};

const SIDE: usize = 256;

#[derive(Default)]
pub(super) struct Galaxy {
    texture: Vec<u8>,
    clusters: Vec<(f32, f32, u8)>,
    angle: f32,
}

fn noise(x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let tx = smooth(x - x.floor());
    let ty = smooth(y - y.floor());
    let lattice = |a: i32, b: i32| {
        (hash((a + ix) as u32 ^ ((b + iy) as u32).wrapping_mul(31337)) >> 16) as f32 / 65535.0
    };
    let top = lattice(0, 0) * (1.0 - tx) + lattice(1, 0) * tx;
    let bottom = lattice(0, 1) * (1.0 - tx) + lattice(1, 1) * tx;
    top * (1.0 - ty) + bottom * ty
}

fn emission(x: f32, y: f32) -> u8 {
    let r = x.hypot(y);
    if r >= 1.0 {
        return 0;
    }
    let coarse = noise(x * 7.0, y * 7.0) - 0.5;
    let dust = noise(x * 26.0, y * 26.0) * 0.67 + noise(x * 68.0, y * 68.0) * 0.33;
    let pitch = y.atan2(x) * 2.0 - 8.3 * (r + 0.18).ln() + coarse * 1.7;
    let ridge = (0.5 + 0.5 * pitch.cos()).powi(2);
    let lane = (0.5 + 0.5 * (pitch - 0.63 + coarse * 0.4).cos()).powi(12);
    let core = (-r * r * 62.0).exp() * 0.82 + (-r * r * 600.0).exp() * 0.42;
    let fall = (1.0 - r.powi(4)).max(0.0) * (1.0 - r * 0.38).max(0.0);
    let arms = (0.025 + ridge * (0.47 + dust * 0.70) + coarse * 0.13) * (1.0 - lane * 0.78) * fall;
    ((core + arms).clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Galaxy {
    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>, camera: (f32, f32)) {
        if self.texture.is_empty() {
            self.texture = (0..SIDE * SIDE)
                .map(|i| {
                    emission(
                        (i % SIDE) as f32 * 2.0 / (SIDE - 1) as f32 - 1.0,
                        (i / SIDE) as f32 * 2.0 / (SIDE - 1) as f32 - 1.0,
                    )
                })
                .collect();
            // Resolve individual star-forming knots within bright arm regions.
            // Their positions rotate with the disk, unlike the foreground sky.
            for i in 0..1350 {
                let key = hash(i);
                let col = (key as usize & 255).min(SIDE - 1);
                let row = (key as usize >> 8 & 255).min(SIDE - 1);
                let strength = self.texture[row * SIDE + col];
                if strength > 61 && strength < 215 {
                    self.clusters.push((
                        2.0 * col as f32 / (SIDE - 1) as f32 - 1.0,
                        2.0 * row as f32 / (SIDE - 1) as f32 - 1.0,
                        strength,
                    ));
                }
            }
        }
        self.angle =
            (self.angle + ctx.dt * (0.075 + ctx.audio.bass * 0.09)) % std::f32::consts::TAU;
        let (s, c) = self.angle.sin_cos();
        let radius = (f.w as f32 * 0.50).min(f.h as f32 * 1.01).max(1.0);
        let tilt = 0.78 + camera.1 * 0.18;
        let slant = -0.13 + camera.0 * 0.14;
        let cx = f.w as f32 * 0.5 + camera.0 * 5.0;
        let cy = f.h as f32 * 0.49 + camera.1 * 2.0;
        let pulse = (ctx.time * 0.36).fract();
        let pigment = |x: i32, sy: i32| {
            let u = (x as f32 - cx) / radius;
            let v = ((sy as f32 * 0.5 - cy) / radius - u * slant) * 2.0 / tilt;
            let squared = u * u + v * v;
            if squared >= 0.99 {
                return INK;
            }
            let tx = (1.0 + u * c + v * s) * (SIDE - 1) as f32 * 0.5;
            let ty = (1.0 + v * c - u * s) * (SIDE - 1) as f32 * 0.5;
            let i = ty as usize * SIDE + tx as usize;
            let lerp = |i| {
                self.texture[i] as f32 * (1.0 - tx.fract())
                    + self.texture[i + 1] as f32 * tx.fract()
            };
            let value = (lerp(i) * (1.0 - ty.fract()) + lerp(i + SIDE) * ty.fract()) / 255.0;
            let wave = (1.0 - (squared - pulse).abs() * 5.0).max(0.0);
            let glow = value * (1.0 + ctx.audio.energy * 0.20 + ctx.audio.mids * wave * 0.42);
            if glow < 0.045 {
                INK
            } else {
                let lane = if value > 0.88 {
                    4
                } else if squared < 0.026 && value > 0.44 {
                    2
                } else if glow > 0.46 {
                    0
                } else if glow > 0.22 {
                    1
                } else {
                    3
                };
                shade(lane, (glow * (1.42 - 0.42 * glow)).min(1.0))
            }
        };
        for y in 0..f.h {
            for x in ((cx - radius) as i32).max(0)..=((cx + radius) as i32).min(f.w - 1) {
                let a = pigment(x, 2 * y);
                let b = pigment(x, 2 * y + 1);
                if a == INK && b == INK {
                    continue;
                }
                if ctx.config.ascii {
                    let v = if a != INK { a } else { b };
                    f.put(
                        x,
                        y,
                        b".,:;+=oxO#%@"[(light_of(v) * 11.0) as usize] as char,
                        v,
                    );
                } else {
                    f.halves(x, y, a, b);
                }
            }
        }
        for &(tx, ty, strength) in &self.clusters {
            let u = tx * c - ty * s;
            let v = tx * s + ty * c;
            let x = (cx + radius * u).round() as i32;
            let sy = ((cy + radius * (v * tilt * 0.5 + u * slant)) * 2.0).round() as i32;
            let ink = shade(
                if strength > 132 { 4 } else { 2 },
                0.27 + strength as f32 / 310.0,
            );
            if ctx.config.ascii {
                f.put(x, sy / 2, '.', ink);
            } else {
                f.half(x, sy, ink);
            }
        }
    }
}
