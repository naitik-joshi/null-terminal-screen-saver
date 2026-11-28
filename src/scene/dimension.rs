use std::f32::consts::{PI, TAU};

use crate::{config::Palette, terminal::Frame, theme::shade};

use super::SceneFrame;

type Point = [f32; 3];

struct Surface {
    p: Point,
    normal: Point,
}

#[derive(Default)]
pub struct Dimension {
    torus: Vec<Surface>,
    sphere: Vec<Surface>,
    cube: Vec<Surface>,
    depth: Vec<f32>,
    theta: f32,
    phi: f32,
    age: f32,
}

impl Dimension {
    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        if self.torus.is_empty() {
            (self.torus, self.sphere, self.cube) = geometry();
        }
        let cells = (f.w * f.h) as usize;
        self.depth.resize(cells, f32::NEG_INFINITY);
        self.depth.fill(f32::NEG_INFINITY);

        self.age += ctx.dt;
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        let pointer = ctx.mouse.map_or(0.0, |(x, _)| x as f32 / f.w as f32 - 0.5);
        self.theta = (self.theta + ctx.dt * (0.43 + intensity * 0.48 + ctx.audio.bass * 0.7)) % TAU;
        self.phi = (self.phi + ctx.dt * (0.26 + ctx.audio.mids * 0.5 + pointer * 0.28)) % TAU;
        let (sa, ca) = (self.theta + 0.37).sin_cos();
        let (sb, cb) = (self.phi + 0.35).sin_cos();
        let rotate = |[x, y, z]: Point| {
            let v = x * sa + z * ca;
            [x * ca - z * sa, y * cb - v * sb, y * sb + v * cb]
        };

        let index = (self.age / 12.0) as usize % 3;
        let phase = self.age % 12.0;
        let blend = (phase.min(12.0 - phase) * 3.8 + 0.2).min(1.0);
        let (mesh, label) = match index {
            0 => (&self.torus, "TORUS"),
            1 => (&self.sphere, "SPHERE"),
            _ => (&self.cube, "CUBE"),
        };
        let radius = (f.h as f32 * 0.32).min(f.w as f32 * 0.20).min(32.0);
        let scale = radius * (0.89 + 0.15 * intensity + 0.18 * ctx.audio.beat);
        let center = (f.w as f32 * 0.5, f.h as f32 * 0.46);
        let stride = if radius < 5.0 { 3 } else { 1 };
        let gradient = b".,:;irsXA253hMH@";
        let deform = ctx.audio.treble * 0.14;

        for item in mesh.iter().step_by(stride) {
            let [x, y, z] = rotate(item.p);
            let [nx, ny, nz] = rotate(item.normal);
            if index < 2 && nz < -0.12 {
                continue;
            }
            let lens = 3.4 / (3.4 - z);
            let dx = (center.0 + x * lens * scale * 2.02 * (1.0 + y * deform)).round() as i32;
            let dy = (center.1 + y * lens * scale).round() as i32;
            if dx < 0 || dx >= f.w || dy < 0 || dy >= f.h {
                continue;
            }
            let slot = &mut self.depth[(dy * f.w + dx) as usize];
            if z <= *slot {
                continue;
            }
            *slot = z;
            let light = if index == 2 {
                0.44 + (z + 1.15) * 0.23
            } else {
                (nx * -0.48 + ny * -0.58 + nz * 0.66).max(0.0) * 0.72 + 0.16
            };
            let ink = shade(
                if ctx.config.theme == Palette::Rgb {
                    (phase + z * 0.6 + 1.0) as usize % 5
                } else if light > 0.70 {
                    0
                } else {
                    1
                },
                (light + ctx.audio.energy * 0.16) * blend,
            );
            let ch =
                gradient[(light.clamp(0.0, 1.0) * (gradient.len() - 1) as f32) as usize] as char;
            f.put(dx, dy, ch, ink);
        }

        if f.w >= 28 && f.h >= 12 {
            let x = f.w - label.len() as i32 - 3;
            f.text(x, 2, label, f.w - x, shade(1, 0.49), ctx.config.ascii);
            for x in [3, f.w - 4] {
                f.put(x, f.h / 2, '+', shade(1, 0.21));
            }
        }
    }
}

fn geometry() -> (Vec<Surface>, Vec<Surface>, Vec<Surface>) {
    let mut torus = Vec::with_capacity(48 * 32);
    let mut sphere = Vec::with_capacity(48 * 25);
    let mut cube = Vec::with_capacity(12 * 36);
    for segment in 0..48 {
        let (sy, cy) = (segment as f32 / 48.0 * TAU).sin_cos();
        for ring in 0..32 {
            let (sr, cr) = (ring as f32 / 32.0 * TAU).sin_cos();
            let r = 0.68 + 0.29 * cr;
            torus.push(Surface {
                p: [r * cy, 0.29 * sr, r * sy],
                normal: [cr * cy, sr, cr * sy],
            });
        }
        for meridian in 0..25 {
            let (sl, cl) = (meridian as f32 / 24.0 * PI).sin_cos();
            let normal = [sl * cy, cl, sl * sy];
            sphere.push(Surface {
                p: normal.map(|x| x * 0.87),
                normal,
            });
        }
    }

    for axis in 0..3 {
        for a in [-0.64, 0.64] {
            for b in [-0.64, 0.64] {
                for t in 0..=35 {
                    let mut p = [0.0; 3];
                    p[axis] = (t as f32 / 35.0 - 0.5) * 1.28;
                    p[(axis + 1) % 3] = a;
                    p[(axis + 2) % 3] = b;
                    cube.push(Surface { p, normal: p });
                }
            }
        }
    }
    (torus, sphere, cube)
}
