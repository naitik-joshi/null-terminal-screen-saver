use std::f32::consts::{PI, TAU};

use crate::{
    config::{DimensionObject, Palette},
    terminal::Frame,
    theme::shade,
};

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
    material: usize,
    morph: f32,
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
        self.theta =
            (self.theta + ctx.dt * (0.23 + intensity * 0.34 + ctx.audio.bass * 0.48)) % TAU;
        self.phi = (self.phi + ctx.dt * (0.16 + ctx.audio.mids * 0.32 + pointer * 0.20)) % TAU;
        let (sa, ca) = (self.theta + 0.37).sin_cos();
        let (sb, cb) = (self.phi + 0.88).sin_cos();
        let rotate = |[x, y, z]: Point| {
            let v = x * sa + z * ca;
            [x * ca - z * sa, y * cb - v * sb, y * sb + v * cb]
        };

        let phase = self.age % 12.0;
        let index = match ctx.config.dimension {
            DimensionObject::Auto => (self.age / 12.0) as usize % 3,
            DimensionObject::Torus => 0,
            DimensionObject::Sphere => 1,
            DimensionObject::Cube => 2,
        };
        if self.material != index {
            self.material = index;
            self.morph = 0.0;
        }
        self.morph = (self.morph + ctx.dt * 2.5).min(1.0);
        let ease = self.morph * self.morph * (3.0 - self.morph * 2.0);
        let blend = if ctx.config.dimension == DimensionObject::Auto {
            ((12.0 - phase) * 2.0).clamp(0.18, 1.0).min(ease.max(0.18))
        } else {
            ease.max(0.22)
        };
        let mesh = [&self.torus, &self.sphere, &self.cube][index];
        let radius = (f.h as f32 * 0.40).min(f.w as f32 * 0.235).min(50.0);
        let scale = radius * (0.82 + 0.23 * intensity + 0.16 * ctx.audio.beat + blend * 0.07);
        let center = (f.w as f32 * 0.50, f.h as f32 * 0.46);
        if f.w >= 30 && f.h >= 14 {
            let rail = if ctx.config.ascii { '-' } else { '─' };
            let tick = if ctx.config.ascii { '+' } else { '┼' };
            for x in
                (3..f.w - 3).filter(|x| (x - center.0 as i32).abs() as f32 > radius * 2.0 + 3.0)
            {
                f.put(
                    x,
                    center.1 as i32,
                    if x % 9 == 0 { tick } else { rail },
                    shade(3, 0.10),
                );
            }
        }
        let stride = if radius < 6.0 {
            4
        } else if radius < 10.0 {
            2
        } else {
            1
        };
        let gradient = if ctx.config.ascii {
            ['.', ':', '+', 'x', 'O', 'X', 'M', '@']
        } else {
            ['·', '⠂', '⠒', '+', '⠿', '░', '▒', '▓']
        };
        let deform = ctx.audio.treble * 0.14 + ctx.audio.beat * 0.047;

        for item in mesh.iter().step_by(stride) {
            let [x, y, z] = rotate(item.p);
            let [nx, ny, nz] = rotate(item.normal);
            if index < 2 && nz < -0.12 {
                continue;
            }
            let lens = 4.0 / (4.0 - z);
            let dx = (center.0
                + x * lens * scale * 1.94 * (1.0 + (y * 3.1 + self.age * 1.2).sin() * deform))
                .round() as i32;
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
                0.42 + (z + 1.1) * 0.27
            } else {
                let diffuse = (nx * -0.57 + ny * -0.61 + nz * 0.55).max(0.0);
                let specular = (nx * -0.30 + ny * -0.33 + nz * 0.89).max(0.0).powi(13);
                let rim = (1.0 - nz.abs()).powi(3) * 0.15;
                0.14 + diffuse * 0.62 + specular * 0.38 + rim
            };
            let lane = if ctx.config.theme == Palette::Rgb {
                (phase + z * 0.6 + 1.0) as usize % 5
            } else if light > 0.88 {
                4
            } else if light > 0.60 {
                0
            } else if nz.abs() < 0.3 {
                3
            } else {
                1
            };
            let ch = gradient[(light.clamp(0.0, 1.0) * (gradient.len() - 1) as f32) as usize];
            let tone = ((light + ctx.audio.energy * 0.13) * 6.0).round() / 6.0;
            f.put(dx, dy, ch, shade(lane, tone * blend));
        }
    }
}

fn geometry() -> (Vec<Surface>, Vec<Surface>, Vec<Surface>) {
    let mut torus = Vec::with_capacity(108 * 55);
    let mut sphere = Vec::with_capacity(108 * 56);
    let mut cube = Vec::with_capacity(12 * 36);
    for segment in 0..108 {
        let (sy, cy) = (segment as f32 / 108.0 * TAU).sin_cos();
        for ring in 0..55 {
            let (sr, cr) = (ring as f32 / 55.0 * TAU).sin_cos();
            let r = 0.68 + 0.29 * cr;
            torus.push(Surface {
                p: [r * cy, 0.29 * sr, r * sy],
                normal: [cr * cy, sr, cr * sy],
            });
        }
        for meridian in 0..56 {
            let (sl, cl) = (meridian as f32 / 55.0 * PI).sin_cos();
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
