//! An artistic projection of an orbiting gas disk and two lensed images.
use super::{SceneFrame, hash};
use crate::{
    terminal::Frame,
    theme::{INK, shade},
};
use std::f32::consts::TAU;

const ASPECT: f32 = 1.94;
const RADII: usize = 144;
const SECTORS: usize = 256;
const INNER: f32 = 1.12;
const OUTER: f32 = 3.62;
const PERSPECTIVE: f32 = 0.069;
const MOTES: usize = 96;

#[derive(Clone, Copy, Default)]
struct Camera {
    tilt: f32,
    roll: f32,
    yaw: f32,
}

impl Camera {
    fn advance(&mut self, ctx: &SceneFrame<'_>, w: i32, h: i32) {
        let drift = ctx.time * 0.19;
        let target = if let Some((x, y)) = ctx.mouse {
            let x = (x as f32 / (w - 1).max(1) as f32).clamp(0.0, 1.0);
            let y = (y as f32 / (h - 1).max(1) as f32).clamp(0.0, 1.0);
            Self {
                tilt: 0.075 + 0.69 * (1.0 - y).powf(1.25),
                roll: (x - 0.5) * 0.68,
                yaw: (x - 0.5) * 1.44,
            }
        } else {
            Self {
                tilt: 0.125 + (1.0 - drift.cos()) * 0.105,
                roll: -0.07 + (drift * 0.75).sin() * 0.12,
                yaw: (drift * 0.48).sin() * 0.38,
            }
        };
        let ease = 1.0 - (-ctx.dt * 3.8).exp();
        self.tilt += (target.tilt - self.tilt) * ease;
        self.roll += (target.roll - self.roll) * ease;
        self.yaw += (target.yaw - self.yaw) * ease;
    }
}

#[derive(Clone, Copy, Default)]
struct Light {
    flux: f32,
    radial: u8,
    sector: u8,
    lane: u8,
}

impl Light {
    fn new(radius: f32, azimuth: f32, flux: f32, lane: u8) -> Self {
        Self {
            flux,
            radial: ((radius - INNER) / (OUTER - INNER) * (RADII - 1) as f32)
                .clamp(0.0, (RADII - 1) as f32) as u8,
            sector: ((azimuth / TAU + 1.0) * SECTORS as f32) as usize as u8,
            lane,
        }
    }

    fn ink(
        self,
        gas: &[u8],
        spin: &[f32; RADII],
        yaw: f32,
        strength: f32,
        treble: f32,
        old: u8,
    ) -> u8 {
        if self.flux == 0.0 {
            return INK;
        }
        let radial = self.radial as usize;
        let angle = spin[radial] + yaw;
        let sector = (angle as usize + self.sector as usize) & (SECTORS - 1);
        let offset = radial * SECTORS;
        let a = gas[offset + sector] as f32;
        let b = gas[offset + ((sector + 1) & (SECTORS - 1))] as f32;
        let variation = (a + (b - a) * angle.fract()) / 255.0;
        let level = self.flux
            * (0.55 + variation * (0.58 + treble * 0.26) + strength * (0.14 + variation * 0.29));
        if level < 0.052 {
            return INK;
        }
        let lane = if level > 0.88 {
            4
        } else {
            usize::from(self.lane)
        };
        if old > 0
            && usize::from((old - 1) / 12) == lane
            && (f32::from((old - 1) % 12) - level * 11.0).abs() < 0.74
        {
            old
        } else {
            shade(lane, level)
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Sample {
    light: Light,
    shadow: bool,
}

impl Sample {
    fn project(x: f32, y: f32, tilt: f32) -> Self {
        let distance2 = x * x + y * y;
        let shadow = distance2 < 1.0;
        let mut light = Light::default();

        // Perspective inversion through the disk plane. The near side can
        // cross the apparent shadow, while gas behind it is occulted.
        let denominator = tilt + PERSPECTIVE * (y - 0.035);
        if denominator > 0.026 {
            let z = (y - 0.035) / denominator;
            let planar_x = x * (1.0 - PERSPECTIVE * z);
            let radius2 = planar_x * planar_x + z * z;
            if (INNER * INNER..OUTER * OUTER).contains(&radius2) && (z >= 0.0 || !shadow) {
                let radius = radius2.sqrt();
                let t = (radius - INNER) / (OUTER - INNER);
                let inner = (1.0 - (radius - 1.23).abs() * 1.85).max(0.0);
                let shoulder = (1.0 - (radius - 1.94).abs() * 1.45).max(0.0);
                let radial_fade = (t * 18.0).min(1.0) * (1.0 - t * t).powi(2);
                let arc = (1.02 - planar_x * 0.16).clamp(0.46, 1.65);
                let facing = if z >= 0.0 { 1.0 } else { 0.49 + tilt * 0.36 };
                let flux = radial_fade
                    * arc
                    * facing
                    * (0.14 + inner * 1.19 + shoulder * 0.25)
                    * (0.78 + 0.22 * (radius * 17.0 + planar_x * 1.4).cos());
                light = Light::new(
                    radius,
                    z.atan2(planar_x),
                    flux,
                    if t < 0.49 { 0 } else { 1 },
                );
            }
        }

        // The raised far image hugs the silhouette. Its crown gets lower
        // as the camera reveals more of the disk's actual far surface.
        if !shadow && distance2 < 2.65 {
            let upper = y < 0.0;
            let lift = if upper {
                1.17 - tilt * 0.18 + x * 0.055
            } else {
                0.94 - tilt * 0.07
            };
            let b = y / lift;
            let r = (x * x + b * b).sqrt();
            let d = r - 1.0;
            if (0.0..0.47).contains(&d) {
                let crown = (1.0 - ((d - 0.104) * 6.2).abs()).max(0.0);
                let filament = (1.0 - ((d - 0.041) * 20.0).abs()).max(0.0);
                let diffuse = (1.0 - d * 2.45).max(0.0);
                let side = (0.98 - x * 0.37).clamp(0.44, 1.55);
                let face = if upper {
                    1.0 - tilt * 0.51
                } else {
                    0.23 - tilt * 0.16
                };
                let flux =
                    (crown * 0.49 + filament * 0.84 + diffuse * diffuse * 0.22) * face * side;
                if flux > light.flux {
                    light = Light::new(
                        1.19 + d * 4.0,
                        (-b.abs()).atan2(x),
                        flux,
                        if d < 0.14 { 0 } else { 2 },
                    );
                }
            }
        }

        // At grazing angles a little vertical thickness survives projection.
        let r = x.abs() / 3.78;
        if tilt < 0.29 && r < 1.0 {
            let spine = 0.08 + tilt * (1.47 - r * 0.38);
            let height = (y - spine).abs() / (0.17 + r * 0.07);
            let flux = (1.0 - height).max(0.0).powi(2)
                * (1.0 - r * r)
                * (0.90 - x * 0.13)
                * (1.0 - tilt / 0.29);
            if flux > light.flux {
                light = Light::new(INNER + r * 1.87, x * 0.92 + height * 0.58, flux, 0);
            }
        }
        Sample { light, shadow }
    }
}

struct Tile {
    x: i32,
    y: i32,
    pixels: [Sample; 2],
}

struct Gas {
    texture: Vec<u8>,
    spin: [f32; RADII],
    speed: [f32; RADII],
}

impl Default for Gas {
    fn default() -> Self {
        Self {
            texture: Vec::new(),
            spin: [0.0; RADII],
            speed: std::array::from_fn(|i| {
                let t = i as f32 / (RADII - 1) as f32;
                25.0 / (0.56 + 2.2 * t).powf(1.4)
            }),
        }
    }
}

impl Gas {
    fn update(&mut self, dt: f32, energy: f32) {
        if self.texture.is_empty() {
            self.texture = (0..RADII * SECTORS)
                .map(|i| {
                    let r = (i / SECTORS) as f32 / (RADII - 1) as f32;
                    let angle = (i % SECTORS) as f32 * TAU / SECTORS as f32;
                    let twist = (angle * 3.0 - r * 18.0).sin();
                    let cloud = (angle * 7.0 + twist * 2.1 + r * 43.0).sin() * 0.5 + 0.5;
                    let threads = (angle * 16.0 + twist + r * 81.0).cos() * 0.5 + 0.5;
                    let grains = (hash(i as u32) & 255) as f32 / 255.0;
                    ((0.17 + cloud.powi(2) * 0.46 + threads.powi(4) * 0.30 + grains * 0.07) * 255.0)
                        as u8
                })
                .collect();
        }
        for (value, speed) in self.spin.iter_mut().zip(self.speed) {
            *value = (*value + dt * speed * (1.0 + energy * 0.62)) % SECTORS as f32;
        }
    }
}

struct Mote {
    radius: f32,
    height: f32,
    phase: f32,
    light: f32,
}

impl Mote {
    fn from_index(i: usize) -> Self {
        let n = hash(i as u32 ^ 0x6a09e667);
        let unit = |bits: u32| ((n >> bits) & 255) as f32 / 255.0;
        Self {
            radius: 2.24 + 2.0 * unit(0),
            height: (unit(8) - 0.5) * (0.16 + 0.66 * unit(0)),
            phase: TAU * unit(16),
            light: 0.10 + unit(24).powi(3) * 0.20,
        }
    }
}

#[derive(Default)]
pub(super) struct Singularity {
    camera: Camera,
    projection: Camera,
    grid: (i32, i32),
    tiles: Vec<Tile>,
    inks: Vec<[u8; 2]>,
    gas: Gas,
    motes: Vec<Mote>,
}

impl Singularity {
    pub fn draw(
        &mut self,
        f: &mut Frame,
        ctx: &SceneFrame<'_>,
        sky: impl Iterator<Item = (f32, f32, f32)>,
    ) {
        let size = (f.w, f.h);
        let radius = (f.h as f32 * 0.215).min(f.w as f32 * 0.069).max(0.5);
        let resized = self.grid != size;
        if resized {
            self.camera.tilt = self.camera.tilt.max(0.125);
            self.inks.clear();
            self.inks.resize((f.w * f.h) as usize, [0; 2]);
        }
        self.camera.advance(ctx, f.w, f.h);

        let reproject = resized
            || (self.projection.tilt - self.camera.tilt).abs() * radius > 0.071
            || (self.projection.roll - self.camera.roll).abs() * radius > 0.055;
        if reproject {
            self.grid = size;
            self.projection = self.camera;
            self.tiles.clear();
        }
        let camera = self.projection;
        let cx = (f.w - 1) as f32 * 0.5;
        let cy = f.h as f32 * (0.54 - camera.tilt * 0.062);
        let radius = radius * (1.0 - camera.tilt * 0.17 - camera.roll.abs() * 0.08);
        let aspect_radius = radius * ASPECT;
        let (sin, cos) = camera.roll.sin_cos();
        if reproject {
            let left = ((cx - aspect_radius * 4.12) as i32).max(0);
            let right = ((cx + aspect_radius * 4.12).ceil() as i32).min(f.w);
            for y in 0..f.h {
                for x in left..right {
                    let sx = (x as f32 - cx) / aspect_radius;
                    let pixel = |offset| {
                        let sy = (y as f32 + offset - cy) / radius;
                        Sample::project(sx * cos + sy * sin, sy * cos - sx * sin, camera.tilt)
                    };
                    let pixels = [pixel(-0.25), pixel(0.25)];
                    if pixels.iter().any(|p| p.shadow || p.light.flux > 0.036) {
                        self.tiles.push(Tile { x, y, pixels });
                    }
                }
            }
        }

        self.gas
            .update(ctx.dt, ctx.audio.energy + ctx.audio.bass * 0.45);
        let strength = ctx.audio.bass.sqrt() * 0.57 + ctx.audio.beat * 0.43;
        let yaw = SECTORS as f32 * (1.0 + self.camera.yaw / TAU);
        let stars = ((f.w * f.h) / 17).max(6) as usize;
        for (i, (x, y, light)) in sky.take(stars).enumerate() {
            let depth = light * light;
            let px = x * f.w as f32 - self.camera.yaw * depth * 3.1;
            let py = y * f.h as f32 + (camera.tilt - 0.2) * depth * 4.2;
            let u = (px - cx) / aspect_radius;
            let v = (py - cy) / radius;
            let r2 = u * u + v * v;
            let deflection = if r2 < 4.9 {
                0.14 / (0.21 + r2) - 0.027
            } else {
                0.0
            };
            let x = (px + u * aspect_radius * deflection).round() as i32;
            let y = (py + v * radius * deflection).round() as i32;
            let glyph = if !ctx.config.ascii && i % 9 == 0 && light > 0.78 {
                '✦'
            } else {
                '.'
            };
            let glow = 0.07 + depth * 0.37 + deflection * 0.75 * light;
            f.put(x, y, glyph, shade(if i % 6 == 0 { 4 } else { 3 }, glow));
        }
        if self.motes.is_empty() {
            self.motes.extend((0..MOTES).map(Mote::from_index));
        }
        for mote in &self.motes {
            let radial = ((mote.radius - INNER) / (OUTER - INNER) * (RADII - 1) as f32)
                .clamp(0.0, (RADII - 1) as f32) as usize;
            let angle = mote.phase - (self.gas.spin[radial] + yaw) * TAU / SECTORS as f32;
            let (orbit_y, orbit_x) = angle.sin_cos();
            let z = orbit_y * mote.radius;
            let magnification = (1.0 - z * PERSPECTIVE).recip();
            let u = orbit_x * mote.radius * magnification;
            let v = (z * camera.tilt + mote.height) * magnification;
            if u * u + v * v < 1.0 {
                continue;
            }
            let x = (cx + (u * cos - v * sin) * aspect_radius).round() as i32;
            let y = (cy + (v * cos + u * sin) * radius).round() as i32;
            let intensity = mote.light * (0.77 + orbit_y * 0.23 + strength * 0.36);
            f.put(
                x,
                y,
                if ctx.config.ascii { '.' } else { '·' },
                shade(2, intensity),
            );
        }

        for &Tile {
            x,
            y,
            pixels: [upper, lower],
        } in &self.tiles
        {
            let last = &mut self.inks[(y * f.w + x) as usize];
            let paint = |pixel: Sample, old| {
                pixel.light.ink(
                    &self.gas.texture,
                    &self.gas.spin,
                    yaw,
                    strength,
                    ctx.audio.treble,
                    old,
                )
            };
            let a = paint(upper, last[0]);
            let b = paint(lower, last[1]);
            *last = [a, b];
            if a == INK && b == INK && !(upper.shadow || lower.shadow) {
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
    use crate::{audio::Signal, config::Config};

    #[test]
    fn projection_reveals_the_disk_with_a_clear_shadow() {
        let edge = |x, y| Sample::project(x, y, 0.12);
        let face = |x, y| Sample::project(x, y, 0.67);
        assert!(edge(0.0, -0.45).shadow && edge(0.0, -0.45).light.flux < 0.02);
        assert!(face(0.0, -0.45).shadow && face(0.0, -0.45).light.flux < 0.02);
        assert!(edge(0.0, -1.16).light.flux > 0.40);
        assert!(edge(-1.7, 0.21).light.flux > 0.25);
        assert!(edge(0.0, 1.55).light.flux < 0.04);
        assert!(face(0.0, 1.55).light.flux > 0.16);
    }

    #[test]
    fn pointer_camera_eases_to_an_inclined_view_and_returns() {
        let mut camera = Camera {
            tilt: 0.125,
            ..Camera::default()
        };
        let config = Config::default();
        let mut ctx = SceneFrame {
            config: &config,
            audio: Signal::default(),
            time: 0.0,
            dt: 1.0 / 60.0,
            mouse: Some((140, 4)),
        };
        camera.advance(&ctx, 150, 40);
        assert!((0.125..0.20).contains(&camera.tilt));
        for _ in 0..90 {
            camera.advance(&ctx, 150, 40);
        }
        assert!(camera.tilt > 0.6 && camera.roll > 0.2);
        ctx.mouse = None;
        for _ in 0..90 {
            camera.advance(&ctx, 150, 40);
        }
        assert!((camera.tilt - 0.125).abs() < 0.015);
    }
}
