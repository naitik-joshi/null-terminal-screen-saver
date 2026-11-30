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

#[derive(Clone, Copy, Default)]
struct Vertex {
    x: f32,
    y: f32,
    z: f32,
    light: f32,
}

#[derive(Default)]
pub struct Dimension {
    torus: Vec<Surface>,
    sphere: Vec<Surface>,
    cube: Vec<Surface>,
    vertices: Vec<Vertex>,
    depth: Vec<f32>,
    colors: Vec<u8>,
    last_tones: Vec<u8>,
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
        let mesh_size = (f.h as usize / 3 + 28).clamp(32, 72);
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
            std::mem::swap(&mut self.colors, &mut self.last_tones);
            self.last_tones.resize(cells, INK);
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

        self.vertices.clear();
        for item in mesh.iter().step_by(if detailed { 1 } else { stride }) {
            let [x, y, z] = rotate(item.p);
            let [nx, ny, nz] = rotate(item.normal);
            if !detailed && index < 2 && nz * (4.0 - z) < nx * x + ny * y - 0.08 {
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
            let light = if index == 2 {
                0.42 + (z + 1.1) * 0.27
            } else {
                let diffuse = (nx * -0.57 + ny * -0.61 + nz * 0.55).max(0.0);
                let specular = (nx * -0.30 + ny * -0.33 + nz * 0.89).max(0.0).powi(13);
                let rim = (1.0 - nz.abs()).powi(3) * 0.14;
                // A second, broad reflection rotates with the surface. Even the
                // sphere has a readable turn under a stationary key light.
                let sheen = (item.normal[0] * 0.76 + item.normal[2] * 0.65)
                    .max(0.0)
                    .powi(4);
                0.13 + diffuse * 0.60 + specular * 0.38 + rim + sheen * 0.09
            };
            if detailed {
                self.vertices.push(Vertex {
                    x: center.0 + x * lens * scale * 1.94 * bulge,
                    y: projected * 2.0,
                    z,
                    light,
                });
                continue;
            }
            if dx < 0 || dx >= f.w || dy < 0 || dy >= rows {
                continue;
            }
            let address = (dy * f.w + dx) as usize;
            if z <= self.depth[address] {
                continue;
            }
            self.depth[address] = z;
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
            let ch = gradient[(light.clamp(0.0, 1.0) * (gradient.len() - 1) as f32) as usize];
            f.put(dx, dy, ch, ink);
        }
        if detailed {
            let rings = self.vertices.len() / mesh_size;
            let wrap = index == 0;
            let mesh = &self.vertices;
            let mut raster = Raster {
                width: f.w,
                rows,
                depth: &mut self.depth,
                tones: &mut self.colors,
                previous: &self.last_tones,
                blend,
                exposure,
                rainbow: (ctx.config.theme == Palette::Rgb).then_some(phase),
            };
            for slice in 0..mesh_size {
                let a = slice * rings;
                let b = (slice + 1) % mesh_size * rings;
                for ring in 0..rings - usize::from(!wrap) {
                    let next = (ring + 1) % rings;
                    let [p, q, r, t] = [
                        mesh[a + ring],
                        mesh[b + ring],
                        mesh[b + next],
                        mesh[a + next],
                    ];
                    raster.triangle(p, q, r);
                    raster.triangle(p, r, t);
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

// Rasterize connected mesh faces at half-row resolution. Both triangles
// share projected edge coordinates, including the wraparound of the torus.
struct Raster<'a> {
    width: i32,
    rows: i32,
    depth: &'a mut [f32],
    tones: &'a mut [u8],
    previous: &'a [u8],
    blend: f32,
    exposure: f32,
    rainbow: Option<f32>,
}

impl Raster<'_> {
    fn triangle(&mut self, a: Vertex, b: Vertex, c: Vertex) {
        let ux = b.x - a.x;
        let uy = b.y - a.y;
        let vx = c.x - a.x;
        let vy = c.y - a.y;
        let area = ux * vy - uy * vx;
        if area.abs() < 0.001 {
            return;
        }
        let inv = 1.0 / area;
        let left = a.x.min(b.x).min(c.x).ceil().max(0.0) as i32;
        let right = (a.x.max(b.x).max(c.x).floor() as i32).min(self.width - 1);
        let top = a.y.min(b.y).min(c.y).ceil().max(0.0) as i32;
        let bottom = (a.y.max(b.y).max(c.y).floor() as i32).min(self.rows - 1);
        for y in top..=bottom {
            let dy = y as f32 - a.y;
            for x in left..=right {
                let dx = x as f32 - a.x;
                let u = (dx * vy - dy * vx) * inv;
                let v = (ux * dy - uy * dx) * inv;
                if u < -0.0001 || v < -0.0001 || u + v > 1.0001 {
                    continue;
                }
                let depth = a.z + u * (b.z - a.z) + v * (c.z - a.z);
                let at = (y * self.width + x) as usize;
                if depth <= self.depth[at] {
                    continue;
                }
                self.depth[at] = depth;
                let light = a.light + u * (b.light - a.light) + v * (c.light - a.light);
                let lane = self.rainbow.map_or_else(
                    || {
                        if light > 0.89 {
                            4
                        } else if light > 0.60 {
                            0
                        } else {
                            1
                        }
                    },
                    |phase| (phase + depth * 0.6 + 1.0) as usize % 5,
                );
                let level = (light + self.exposure).clamp(0.0, 1.0) * self.blend;
                let old = self.previous[at];
                self.tones[at] = if old > 0
                    && usize::from(old - 1) / 12 == lane
                    && (((old - 1) % 12) as f32 - level * 11.0).abs() < 0.79
                {
                    old
                } else {
                    shade(lane, level)
                };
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
    let mut cube = Vec::with_capacity(12 * (segments * 2 + 1));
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
                for t in 0..=segments * 2 {
                    let mut p = [0.0; 3];
                    p[axis] = (t as f32 / (segments * 2) as f32 - 0.5) * 1.28;
                    p[(axis + 1) % 3] = a;
                    p[(axis + 2) % 3] = b;
                    cube.push(Surface { p, normal: p });
                }
            }
        }
    }
    (torus, sphere, cube)
}
