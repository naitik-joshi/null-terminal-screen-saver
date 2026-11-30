use std::f32::consts::{PI, TAU};

use crate::{
    config::{DimensionObject, Palette},
    terminal::Frame,
    theme::{INK, shade},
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
    colors: Vec<u8>,
    mesh_size: usize,
    pointer: f32,
    theta: f32,
    phi: f32,
    age: f32,
    material: usize,
    morph: f32,
}

impl Dimension {
    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let mesh_size = (f.h as usize / 8 * 16 + 48).clamp(48, 144);
        if self.mesh_size != mesh_size {
            self.mesh_size = mesh_size;
            (self.torus, self.sphere, self.cube) = geometry(mesh_size);
        }

        self.age += ctx.dt;
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        let pointer = ctx.mouse.map_or(0.0, |(x, _)| x as f32 / f.w as f32 - 0.5);
        self.pointer += (pointer - self.pointer) * (ctx.dt * 3.1).min(1.0);
        self.theta =
            (self.theta + ctx.dt * (0.23 + intensity * 0.34 + ctx.audio.bass * 0.48)) % TAU;
        self.phi = (self.phi + ctx.dt * (0.16 + ctx.audio.mids * 0.32 + self.pointer * 0.32)) % TAU;
        let (sa, ca) = (self.theta + 0.37).sin_cos();
        let (sb, cb) = (self.phi + 0.88).sin_cos();
        let rotate = |[x, y, z]: Point| {
            let v = x * sa + z * ca;
            [x * ca - z * sa, y * cb - v * sb, y * sb + v * cb]
        };

        let phase = self.age % 12.0;
        let index = match ctx.config.dimension {
            DimensionObject::Auto => 0,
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
        let blend = ease.max(0.22);
        let detailed = index < 2 && !ctx.config.ascii;
        let sub = if detailed { 2 } else { 1 };
        let rows = f.h * sub;
        let cells = (f.w * rows) as usize;
        self.depth.resize(cells, f32::NEG_INFINITY);
        self.depth.fill(f32::NEG_INFINITY);
        if detailed {
            self.colors.resize(cells, INK);
            self.colors.fill(INK);
        }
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
        let deform = ctx.audio.treble * 0.11 + ctx.audio.beat * 0.032;
        let deformation_phase = self.age * 1.2;
        let exposure = 0.13 * ctx.audio.energy;

        for item in mesh.iter().step_by(stride) {
            let [x, y, z] = rotate(item.p);
            let [nx, ny, nz] = rotate(item.normal);
            if index < 2 && nz < -0.12 {
                continue;
            }
            let lens = 4.0 / (4.0 - z);
            let bulge = if deform > 0.003 {
                1.0 + (y * 3.1 + deformation_phase).sin() * deform
            } else {
                1.0
            };
            let dx = (center.0 + x * lens * scale * 1.94 * bulge).round() as i32;
            let projected = center.1 + y * lens * scale;
            let dy = if detailed {
                (projected * 2.0 + 0.5).floor() as i32
            } else {
                projected.round() as i32
            };
            if dx < 0 || dx >= f.w || dy < 0 || dy >= rows {
                continue;
            }
            let address = (dy * f.w + dx) as usize;
            if z <= self.depth[address] {
                continue;
            }
            self.depth[address] = z;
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
            let tone = ((light + exposure) * 8.0).round() * 0.125;
            let ink = shade(lane, tone * blend);
            if detailed {
                self.colors[address] = ink;
            } else {
                let ch = gradient[(light.clamp(0.0, 1.0) * (gradient.len() - 1) as f32) as usize];
                f.put(dx, dy, ch, ink);
            }
        }
        if detailed {
            for row in self.colors.chunks_exact_mut(f.w as usize) {
                for x in 1..row.len().saturating_sub(1) {
                    if row[x] == INK && close_tones(row[x - 1], row[x + 1]) {
                        row[x] = row[x - 1];
                    }
                }
            }
            for row in 0..f.h {
                let top = (row * 2 * f.w) as usize;
                let bottom = top + f.w as usize;
                for x in 0..f.w as usize {
                    let upper = self.colors[top + x];
                    let lower = self.colors[bottom + x];
                    if close_tones(upper, lower) {
                        f.put(x as i32, row, '█', upper);
                    } else if upper != INK && lower != INK {
                        // Reduce narrow single-cell seams inside the surface while
                        // retaining sub-cell detail at the lit limb and silhouette.
                        let (hi, lo) = (upper.max(lower), upper.min(lower));
                        if (hi - 1) / 12 == (lo - 1) / 12 {
                            f.put(x as i32, row, '█', lo.midpoint(hi));
                        } else {
                            f.halves(x as i32, row, upper, lower);
                        }
                    } else if upper != INK || lower != INK {
                        f.halves(x as i32, row, upper, lower);
                    }
                }
            }
        }
    }
}

fn close_tones(a: u8, b: u8) -> bool {
    a != INK && b != INK && (a - 1) / 12 == (b - 1) / 12 && a.abs_diff(b) <= 2
}

fn geometry(segments: usize) -> (Vec<Surface>, Vec<Surface>, Vec<Surface>) {
    let rings = (segments / 2).max(24);
    let mut torus = Vec::with_capacity(segments * rings);
    let mut sphere = Vec::with_capacity(segments * (rings + 1));
    let mut cube = Vec::with_capacity(12 * 36);
    let torus_ring: Vec<_> = (0..rings)
        .map(|i| (i as f32 / rings as f32 * TAU).sin_cos())
        .collect();
    let sphere_ring: Vec<_> = (0..=rings)
        .map(|i| (i as f32 / rings as f32 * PI).sin_cos())
        .collect();
    for segment in 0..segments {
        let (sy, cy) = (segment as f32 / segments as f32 * TAU).sin_cos();
        for &(sr, cr) in &torus_ring {
            let r = 0.68 + 0.29 * cr;
            torus.push(Surface {
                p: [r * cy, 0.29 * sr, r * sy],
                normal: [cr * cy, sr, cr * sy],
            });
        }
        for &(sl, cl) in &sphere_ring {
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
