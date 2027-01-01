//! A rotating emissive disk. Expensive spiral and dust calculations are baked
//! once in face-on coordinates and the camera samples that texture.
use super::{SceneFrame, hash};
use crate::{
    canvas::{ease, noise},
    terminal::Frame,
    theme::flow,
};

const SIDE: usize = 320;
const STEPS: f32 = 10.0;

/// A star that goes off where somebody clicked.
struct Nova {
    u: f32,
    v: f32,
    age: f32,
}

#[derive(Default)]
pub(super) struct Galaxy {
    texture: Vec<u8>,
    clusters: Vec<(f32, f32, u8)>,
    angle: f32,
    spin: f32,
    novas: Vec<Nova>,
    last: Option<(i32, i32)>,
}

fn emission(x: f32, y: f32) -> u8 {
    let r = x.hypot(y);
    if r >= 1.0 {
        return 0;
    }
    let coarse = noise(x * 7.0, y * 7.0) - 0.5;
    let dust = noise(x * 24.0, y * 24.0) * 0.67 + noise(x * 58.0, y * 58.0) * 0.33;
    let pitch = y.atan2(x) * 2.0 - 8.3 * (r + 0.18).ln() + coarse * 1.5;
    let ridge = (0.5 + 0.5 * pitch.cos()).powi(2);
    let lane = (0.5 + 0.5 * (pitch - 0.63 + coarse * 0.4).cos()).powi(12);
    let core = (-r * r * 46.0).exp() * 0.84 + (-r * r * 420.0).exp() * 0.40;
    let fall = (1.0 - r.powi(3)).max(0.0) * (1.0 - r * 0.38).max(0.0);
    let arms = (0.075 + ridge * (0.50 + dust * 0.62) + coarse * 0.13) * (1.0 - lane * 0.74) * fall;
    ((core + arms).clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Galaxy {
    fn bake(&mut self) {
        let at = |i: usize| i as f32 * 2.0 / (SIDE - 1) as f32 - 1.0;
        self.texture = (0..SIDE * SIDE)
            .map(|i| emission(at(i % SIDE), at(i / SIDE)))
            .collect();
        // Resolve individual knots of young stars within the bright arms.
        for i in 0..520 {
            let key = hash(i);
            let (col, row) = (key as usize % SIDE, (key >> 12) as usize % SIDE);
            let strength = self.texture[row * SIDE + col];
            if strength > 88 && strength < 215 {
                self.clusters.push((at(col), at(row), strength));
            }
        }
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>, camera: (f32, f32)) {
        if self.texture.is_empty() {
            self.bake();
        }
        // Sweeping the pointer across the disk drags it round.
        let stir = match (self.last, ctx.mouse) {
            (Some(a), Some(b)) => {
                let (cx, cy) = (f.w as f32 * 0.5, f.h as f32 * 0.5);
                let (rx, ry) = ((b.0 as f32 - cx) * 0.5, b.1 as f32 - cy);
                let (dx, dy) = ((b.0 - a.0) as f32 * 0.5, (b.1 - a.1) as f32);
                (rx * dy - ry * dx) / (rx * rx + ry * ry + 30.0)
            }
            _ => 0.0,
        };
        self.last = ctx.mouse;
        self.spin = ease(self.spin, 0.0, 1.1, ctx.dt) + stir * 0.55;
        self.spin = self.spin.clamp(-1.6, 1.6);
        self.angle = (self.angle + ctx.dt * (0.075 + ctx.audio.bass * 0.10 + self.spin))
            .rem_euclid(std::f32::consts::TAU);
        let (s, c) = self.angle.sin_cos();
        let radius = (f.w as f32 * 0.54).min(f.h as f32 * 1.16).max(1.0);
        let tilt = 0.78 + camera.1 * 0.22;
        let slant = -0.13 + camera.0 * 0.16;
        let cx = f.w as f32 * 0.5 + camera.0 * 5.0;
        let cy = f.h as f32 * 0.50 + camera.1 * 2.0;

        if let Some((x, y)) = ctx.click {
            let u = (x as f32 - cx) / radius;
            let v = ((y as f32 - cy) / radius - u * slant) * 2.0 / tilt;
            self.novas.truncate(5);
            self.novas.push(Nova {
                u: u * c + v * s,
                v: v * c - u * s,
                age: 0.0,
            });
        }
        for nova in &mut self.novas {
            nova.age += ctx.dt;
        }
        self.novas.retain(|nova| nova.age < 2.6);

        let wave = (ctx.time * 0.36).fract();
        let lift = 1.0 + ctx.audio.energy * 0.22;
        let light = |x: f32, y: f32| {
            let u = (x - cx) / radius;
            let v = ((y - cy) / radius - u * slant) * 2.0 / tilt;
            let squared = u * u + v * v;
            if squared >= 0.98 {
                return 0.0;
            }
            let (px, py) = (u * c + v * s, v * c - u * s);
            let half = (SIDE - 2) as f32 * 0.5;
            let (tx, ty) = ((1.0 + px) * half, (1.0 + py) * half);
            let i = ty as usize * SIDE + tx as usize;
            let (fx, fy) = (tx.fract(), ty.fract());
            let row = |i: usize| {
                f32::from(self.texture[i]) * (1.0 - fx) + f32::from(self.texture[i + 1]) * fx
            };
            let value = (row(i) * (1.0 - fy) + row(i + SIDE) * fy) / 255.0;
            let beat = (1.0 - (squared - wave).abs() * 5.0).max(0.0) * ctx.audio.mids * 0.42;
            let mut glow = value * (lift + beat);
            for nova in &self.novas {
                let distance = (px - nova.u).hypot(py - nova.v);
                let fade = (1.0 - nova.age / 2.6).powi(2);
                let shell = (1.0 - (distance - nova.age * 0.20).abs() * 26.0).max(0.0);
                glow += fade * (shell * 0.55 + (-distance * distance * 900.0).exp() * 1.3);
            }
            // Flat steps of light keep neighbouring cells in one run.
            let glow = (glow * (1.42 - 0.42 * glow)).clamp(0.0, 1.0);
            (glow * STEPS).round() / STEPS
        };
        let reach = radius * 1.0;
        for y in 0..f.h {
            let fy = y as f32;
            for x in ((cx - reach) as i32).max(0)..=((cx + reach) as i32).min(f.w - 1) {
                let fx = x as f32;
                let four = [
                    light(fx + 0.25, fy + 0.25),
                    light(fx + 0.75, fy + 0.25),
                    light(fx + 0.25, fy + 0.75),
                    light(fx + 0.75, fy + 0.75),
                ];
                // A single step is too small to be worth an edge of its own.
                let high = four.iter().copied().fold(0.0, f32::max);
                let low = four.iter().copied().fold(1.0, f32::min);
                let single = low > 0.0 && high - low < 1.5 / STEPS;
                f.glow(x, y, if single { [high; 4] } else { four });
            }
        }
        for &(tx, ty, strength) in &self.clusters {
            let u = tx * c - ty * s;
            let v = tx * s + ty * c;
            let x = cx + radius * u;
            let y = cy + radius * (v * tilt * 0.5 + u * slant);
            f.speck(
                (x * 2.0) as i32,
                (y * 2.0) as i32,
                flow(0.30 + f32::from(strength) / 255.0),
            );
        }
    }
}
