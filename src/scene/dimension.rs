use std::f32::consts::{PI, TAU};

use crate::{
    canvas::{ease, lerp, smooth},
    config::DimensionObject,
    terminal::Frame,
};

use super::SceneFrame;

type Vec3 = [f32; 3];

/// A mesh corner in the object's own space.
#[derive(Clone, Copy)]
struct Corner {
    at: Vec3,
    normal: Vec3,
    /// Position on the surface, for the pattern carved into it.
    u: f32,
    v: f32,
}

/// The same corner on screen, with everything the surface needs to be lit.
#[derive(Clone, Copy, Default)]
struct Vertex {
    x: f32,
    y: f32,
    z: f32,
    normal: Vec3,
    u: f32,
    v: f32,
}

struct Mesh {
    corners: Vec<Corner>,
    faces: Vec<[u32; 4]>,
}

#[derive(Default)]
pub struct Dimension {
    meshes: Option<[Mesh; 3]>,
    vertices: Vec<Vertex>,
    depth: Vec<f32>,
    light: Vec<f32>,
    shown: usize,
    arrival: f32,
    theta: f32,
    phi: f32,
    /// Spin left over from dragging or a click, about each axis.
    spin: (f32, f32),
    last: Option<(i32, i32)>,
    shock: f32,
    age: f32,
}

impl Dimension {
    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let index = match ctx.config.dimension {
            DimensionObject::Auto | DimensionObject::Torus => 0,
            DimensionObject::Sphere => 1,
            DimensionObject::Cube => 2,
        };
        if self.shown != index {
            self.shown = index;
            self.arrival = 0.0;
        }
        self.arrival = (self.arrival + ctx.dt * 1.4).min(1.0);
        self.turn(f, ctx);

        let meshes = self
            .meshes
            .get_or_insert_with(|| [torus(), sphere(), cube()]);
        let mesh = &meshes[index];
        let (w, rows) = ((f.w * 2) as usize, (f.h * 2) as usize);
        self.depth.clear();
        self.depth.resize(w * rows, f32::NEG_INFINITY);
        self.light.clear();
        self.light.resize(w * rows, 0.0);

        let intensity = f32::from(ctx.config.intensity) * 0.01;
        let settle = smooth(0.0, 1.0, self.arrival);
        let radius = (f.h as f32 * 0.43).min(f.w as f32 * 0.24);
        let scale = radius
            * (0.80 + 0.14 * intensity + 0.12 * ctx.audio.beat + 0.10 * self.shock)
            * (0.72 + 0.28 * settle);
        let (cx, cy) = (f.w as f32 * 0.5, f.h as f32 * 0.49);
        let (sa, ca) = self.theta.sin_cos();
        let (sb, cb) = self.phi.sin_cos();
        let rotate = |[x, y, z]: Vec3| {
            let (x, z) = (x * ca - z * sa, x * sa + z * ca);
            [x, y * cb - z * sb, y * sb + z * cb]
        };
        let ripple = ctx.audio.treble * 0.09 + ctx.audio.beat * 0.03 + self.shock * 0.07;
        self.vertices.clear();
        self.vertices.extend(mesh.corners.iter().map(|corner| {
            let swell = 1.0 + (corner.at[1] * 5.2 - self.age * 2.6).sin() * ripple;
            let [x, y, z] = rotate(corner.at.map(|v| v * swell));
            let lens = 4.0 / (4.0 - z);
            Vertex {
                // Quarter cells: two across for each column, two down for each row.
                x: (cx + x * lens * scale * 1.97) * 2.0,
                y: (cy + y * lens * scale) * 2.0,
                z,
                normal: rotate(corner.normal),
                u: corner.u,
                v: corner.v,
            }
        }));

        let pulse = ctx.audio.beat * 0.8 + self.shock;
        let hum = ctx.audio.energy * 0.16;
        let shine = |normal: Vec3, u: f32, v: f32| {
            let [nx, ny, nz] = normal;
            let (groove, glow) = carve(index, u, v, nz, self.age);
            let key = (nx * -0.52 - ny * 0.62 + nz * 0.58).max(0.0);
            let fill = (nx * 0.70 + ny * 0.28 + nz * 0.25).max(0.0);
            let gloss = (nx * -0.29 - ny * 0.35 + nz * 0.89).max(0.0);
            let gloss = gloss * gloss * gloss * gloss;
            let gloss = gloss * gloss * gloss;
            let rim = (1.0 - nz.max(0.0)).powi(3) * 0.20;
            let body = 0.07 + key * 0.56 + fill * 0.12 + rim + hum;
            ((body * groove + gloss * 0.52 * groove) + glow * (0.10 + pulse * 0.75)) * settle
        };
        let mut raster = Raster {
            w: w as i32,
            rows: rows as i32,
            depth: &mut self.depth,
            light: &mut self.light,
        };
        for face in &mesh.faces {
            let [a, b, c, d] = face.map(|i| self.vertices[i as usize]);
            // Half of every closed mesh faces away. Skip it before any pixels.
            if (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) > 0.0 {
                raster.triangle(a, b, c, &shine);
            }
            if (c.x - a.x) * (d.y - a.y) - (c.y - a.y) * (d.x - a.x) > 0.0 {
                raster.triangle(a, c, d, &shine);
            }
        }
        for y in 0..f.h as usize {
            let (top, bottom) = (y * 2 * w, (y * 2 + 1) * w);
            for x in 0..f.w as usize {
                let (a, b) = (x * 2, x * 2 + 1);
                let light = [
                    self.light[top + a],
                    self.light[top + b],
                    self.light[bottom + a],
                    self.light[bottom + b],
                ];
                f.glow(x as i32, y as i32, light);
            }
        }
    }

    fn turn(&mut self, f: &Frame, ctx: &SceneFrame<'_>) {
        self.age = (self.age + ctx.dt) % 4096.0;
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        if let (Some(a), Some(b)) = (self.last, ctx.mouse) {
            self.spin.0 -= (b.0 - a.0) as f32 * 6.0 / f.w as f32;
            self.spin.1 -= (b.1 - a.1) as f32 * 3.6 / f.h as f32;
        }
        self.last = ctx.mouse;
        if let Some((x, y)) = ctx.click {
            self.spin.0 -= (x as f32 / f.w as f32 - 0.5) * 11.0;
            self.spin.1 -= (y as f32 / f.h as f32 - 0.5) * 7.0;
            self.shock = 1.0;
        }
        self.shock = ease(self.shock, 0.0, 3.4, ctx.dt);
        self.spin.0 = ease(self.spin.0, 0.0, 1.5, ctx.dt).clamp(-9.0, 9.0);
        self.spin.1 = ease(self.spin.1, 0.0, 1.5, ctx.dt).clamp(-9.0, 9.0);
        let bass = ctx.audio.bass * 0.48;
        self.theta = (self.theta + ctx.dt * (0.20 + intensity * 0.26 + bass + self.spin.0)) % TAU;
        self.phi = (self.phi + ctx.dt * (0.15 + ctx.audio.mids * 0.30 + self.spin.1)) % TAU;
    }
}

/// How deep the surface is cut at a point, and how much light the cut gives off.
fn carve(object: usize, u: f32, v: f32, facing: f32, age: f32) -> (f32, f32) {
    // Distance to the nearest line of a repeating grid, from 0 on it to 1 between.
    let line = |at: f32| ((at - at.floor()) * 2.0 - 1.0).abs();
    match object {
        // Three channels wind round the ring.
        0 => {
            let cut = smooth(0.10, 0.20, 1.0 - line(u * 3.0 + v * 2.0));
            (0.22 + 0.78 * cut, 1.0 - cut)
        }
        // Bands of weather on a slow marble.
        1 => {
            let swirl = (v * 21.0 + (u * TAU * 2.0 + v * 7.0).sin() * 1.3 + age * 0.10).sin();
            let storm = (v * 47.0 + (u * TAU * 3.0 - v * 11.0).cos() * 1.9).sin();
            (
                0.74 + swirl * 0.34 + storm * 0.13,
                (swirl * 0.5 + 0.5).powi(6) * 0.8,
            )
        }
        // A cube of cubes.
        _ => {
            let seam = |at: f32| smooth(0.05, 0.13, (at * 3.0 - (at * 3.0).round()).abs());
            // Seams on a face seen edge-on are too fine to draw, so they soften.
            let seam = lerp(0.8, seam(u).min(seam(v)), smooth(0.16, 0.40, facing));
            (0.10 + 0.90 * seam, 1.0 - seam)
        }
    }
}

struct Raster<'a> {
    w: i32,
    rows: i32,
    depth: &'a mut [f32],
    light: &'a mut [f32],
}

impl Raster<'_> {
    fn triangle(
        &mut self,
        a: Vertex,
        b: Vertex,
        c: Vertex,
        shine: &impl Fn(Vec3, f32, f32) -> f32,
    ) {
        let (ux, uy, vx, vy) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
        let area = ux * vy - uy * vx;
        if area.abs() < 0.001 {
            return;
        }
        let inv = 1.0 / area;
        let left = a.x.min(b.x).min(c.x).ceil().max(0.0) as i32;
        let right = (a.x.max(b.x).max(c.x).floor() as i32).min(self.w - 1);
        let top = a.y.min(b.y).min(c.y).ceil().max(0.0) as i32;
        let bottom = (a.y.max(b.y).max(c.y).floor() as i32).min(self.rows - 1);
        for y in top..=bottom {
            let dy = y as f32 - a.y;
            for x in left..=right {
                let dx = x as f32 - a.x;
                let p = (dx * vy - dy * vx) * inv;
                let q = (ux * dy - uy * dx) * inv;
                if p < -0.0001 || q < -0.0001 || p + q > 1.0001 {
                    continue;
                }
                let mix = |a: f32, b: f32, c: f32| a + p * (b - a) + q * (c - a);
                let depth = mix(a.z, b.z, c.z);
                let at = (y * self.w + x) as usize;
                if depth > self.depth[at] {
                    self.depth[at] = depth;
                    let n: Vec3 =
                        std::array::from_fn(|i| mix(a.normal[i], b.normal[i], c.normal[i]));
                    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(0.01);
                    self.light[at] = shine(
                        n.map(|v| v / length),
                        mix(a.u, b.u, c.u),
                        mix(a.v, b.v, c.v),
                    );
                }
            }
        }
    }
}

/// Stitch a grid of corners into faces. Both directions repeat their first
/// corner at the end, so surface positions never jump across a face.
fn stitch(across: usize, down: usize, corner: impl Fn(f32, f32) -> Corner) -> Mesh {
    let corners: Vec<_> = (0..=across)
        .flat_map(|i| (0..=down).map(move |j| (i, j)))
        .map(|(i, j)| corner(i as f32 / across as f32, j as f32 / down as f32))
        .collect();
    let at = |i: usize, j: usize| (i * (down + 1) + j) as u32;
    let faces = (0..across)
        .flat_map(|i| (0..down).map(move |j| (i, j)))
        .map(|(i, j)| {
            outward(
                &corners,
                [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)],
            )
        })
        .collect();
    Mesh { corners, faces }
}

/// Order a face so that it winds the same way seen from outside, whatever the
/// direction its surface was laid out in.
fn outward(corners: &[Corner], face: [u32; 4]) -> [u32; 4] {
    let [a, b, c, d] = face.map(|i| corners[i as usize]);
    // Diagonals, because one edge shrinks to nothing at a pole.
    let side = |p: Corner, q: Corner| -> Vec3 { std::array::from_fn(|i| q.at[i] - p.at[i]) };
    let (u, v) = (side(a, c), side(b, d));
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let facing: f32 = (0..3)
        .map(|i| normal[i] * (a.normal[i] + c.normal[i]))
        .sum();
    if facing < 0.0 {
        [face[3], face[2], face[1], face[0]]
    } else {
        face
    }
}

fn torus() -> Mesh {
    stitch(56, 24, |u, v| {
        let (sy, cy) = (u * TAU).sin_cos();
        let (sr, cr) = (v * TAU).sin_cos();
        let r = 0.70 + 0.30 * cr;
        Corner {
            at: [r * cy, 0.30 * sr, r * sy],
            normal: [cr * cy, sr, cr * sy],
            u,
            v,
        }
    })
}

fn sphere() -> Mesh {
    stitch(44, 22, |u, v| {
        let (sy, cy) = (u * TAU).sin_cos();
        let (sl, cl) = (v * PI).sin_cos();
        let normal = [sl * cy, cl, sl * sy];
        Corner {
            at: normal.map(|v| v * 0.90),
            normal,
            u,
            v,
        }
    })
}

fn cube() -> Mesh {
    let mut mesh = Mesh {
        corners: Vec::new(),
        faces: Vec::new(),
    };
    for axis in 0..3 {
        for side in [-1.0, 1.0] {
            let first = mesh.corners.len() as u32;
            let face = stitch(6, 6, |u, v| {
                let mut at = [0.0; 3];
                at[axis] = side * 0.60;
                at[(axis + 1) % 3] = (u - 0.5) * 1.20;
                at[(axis + 2) % 3] = (v - 0.5) * 1.20;
                let mut normal = [0.0; 3];
                normal[axis] = side;
                Corner { at, normal, u, v }
            });
            mesh.corners.extend(face.corners);
            mesh.faces
                .extend(face.faces.iter().map(|face| face.map(|i| i + first)));
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Signal, config::Config};

    fn play(object: DimensionObject, ticks: usize, click: Option<usize>) -> (Frame, f32) {
        let config = Config {
            dimension: object,
            ..Config::default()
        };
        let mut scene = Dimension::default();
        let mut frame = Frame::new(120, 36);
        for tick in 0..ticks {
            frame.clear();
            scene.draw(
                &mut frame,
                &SceneFrame {
                    dt: 1.0 / 60.0,
                    time: tick as f32 / 60.0,
                    config: &config,
                    audio: Signal::default(),
                    mouse: None,
                    click: (click == Some(tick)).then_some((110, 18)),
                },
            );
        }
        (frame, scene.theta)
    }

    #[test]
    fn every_object_is_solid_from_any_side() {
        for object in [
            DimensionObject::Torus,
            DimensionObject::Sphere,
            DimensionObject::Cube,
        ] {
            for ticks in [60, 190, 420] {
                let filled = play(object, ticks, None).0.occupied();
                assert!(filled > 420, "{object:?} after {ticks}: {filled}");
            }
        }
    }

    #[test]
    fn a_click_sets_the_object_spinning() {
        let calm = play(DimensionObject::Torus, 40, None).1;
        let flicked = play(DimensionObject::Torus, 40, Some(5)).1;
        assert!((calm - flicked).abs() > 1.0);
    }
}
