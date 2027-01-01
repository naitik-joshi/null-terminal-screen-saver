use std::f32::consts::{PI, TAU};

use crate::{
    audio::{BANDS, Levels},
    canvas::{Pillar, Raster, Sparks, ease, lerp, noise, smooth},
    config::{SpectrumColor, SpectrumStyle},
    terminal::Frame,
    theme::{INK, Ink, hue},
};

use super::{SceneFrame, hash};

/// Terrain keeps this many past moments, one for every frame of analysis.
const MEMORY: usize = 72;
const MEMORY_STEP: f32 = 1.0 / 30.0;

/// A ring that a click sends outward through the sound.
#[derive(Clone, Copy)]
struct Ripple {
    at: f32,
    age: f32,
}

#[derive(Default)]
pub struct Spectrum {
    values: Levels,
    /// Markers that stay at the top for a moment and then drop.
    peaks: Levels,
    falls: Levels,
    /// The same sound a moment later and much calmer, for what stands behind.
    haze: Levels,
    /// How sharply each band has just jumped.
    hits: Levels,
    /// 1 in silence, 0 while music plays. Blends the resting motion in.
    rest: f32,
    /// Where the pointer is pushing, along the spectrum, and how hard.
    touch: (f32, f32),
    /// Pointer height, for shapes that lean toward it.
    lean: f32,
    ripples: Vec<Ripple>,
    /// Ages of the last few beats, which travel outward as rings.
    beats: Vec<f32>,
    beat: f32,
    /// Seconds of silence since the last quiet pulse.
    calm: f32,
    spin: f32,
    history: Vec<[f32; BANDS]>,
    head: usize,
    clock: f32,
    time: f32,
    dice: u32,
    sparks: Sparks,
    raster: Raster,
    pillar: Pillar,
    /// Distance and turn of every dot, for Halo.
    polar: Vec<(f32, f32)>,
    polar_size: (i32, i32),
    style: SpectrumStyle,
}

impl Spectrum {
    pub fn draw(&mut self, frame: &mut Frame, ctx: &SceneFrame<'_>) {
        if self.style != ctx.config.spectrum {
            self.style = ctx.config.spectrum;
            self.sparks.clear();
        }
        self.listen(frame, ctx);
        if frame.w <= 7 || frame.h <= 5 {
            return;
        }
        match ctx.config.spectrum {
            SpectrumStyle::Mirror => self.mirror(frame, ctx),
            SpectrumStyle::Ribbon => self.ribbon(frame, ctx),
            SpectrumStyle::Halo => self.halo(frame, ctx),
            SpectrumStyle::Terrain => self.terrain(frame, ctx),
        }
    }

    fn listen(&mut self, frame: &Frame, ctx: &SceneFrame<'_>) {
        let dt = ctx.dt;
        let gain = (0.70 + f32::from(ctx.config.intensity) * 0.0046) * ctx.audio.presence;
        let bands = &ctx.audio.bands;
        for i in 0..BANDS {
            // Notes stand out from their neighbours instead of blurring into them.
            let around = &bands[i.saturating_sub(4)..(i + 5).min(BANDS)];
            let mean = around.iter().sum::<f32>() / around.len() as f32;
            let source = ((bands[i] * 0.86 + (bands[i] - mean) * 0.95) * gain).clamp(0.0, 1.0);
            let value = &mut self.values[i];
            let jump = source - *value;
            *value = ease(*value, source, if jump > 0.0 { 30.0 } else { 8.5 }, dt);
            self.hits[i] = ease(self.hits[i], 0.0, 7.0, dt).max(jump.max(0.0));
            self.haze[i] = ease(self.haze[i], source, if jump > 0.0 { 3.4 } else { 1.3 }, dt);
            if *value >= self.peaks[i] {
                (self.peaks[i], self.falls[i]) = (*value, -0.34);
            } else {
                // It hangs while this is negative, then falls faster and faster.
                self.falls[i] += dt * 1.5;
                self.peaks[i] = (self.peaks[i] - self.falls[i].max(0.0) * dt * 1.6).max(*value);
            }
        }
        self.time = ctx.time;
        self.rest = ease(self.rest, 1.0 - ctx.audio.presence.min(1.0), 2.6, dt);
        if dt == 0.0 {
            self.rest = 1.0 - ctx.audio.presence.min(1.0);
        }
        self.beats.iter_mut().for_each(|age| *age += dt);
        self.beats.retain(|&age| age < 1.5);
        if ctx.audio.beat > 0.34 && ctx.audio.beat > self.beat + 0.06 && self.beats.len() < 5 {
            self.beats.push(0.0);
        }
        self.beat = ctx.audio.beat.max(self.beat - dt * 3.0);
        self.calm = if self.rest > 0.9 { self.calm + dt } else { 0.0 };
        if self.calm > 3.4 {
            self.calm = 0.0;
            self.beats.push(0.0);
        }
        self.spin = (self.spin + dt * (0.05 + ctx.audio.energy * ctx.audio.presence * 0.22)) % 1.0;
        let held = ctx.mouse.map(|(x, y)| {
            (
                x as f32 / frame.w.max(2) as f32,
                y as f32 / frame.h.max(2) as f32 - 0.5,
            )
        });
        if let Some((x, y)) = held {
            // Arrive where the pointer is instead of sliding in from elsewhere.
            let rate = if self.touch.1 < 0.05 { 1e3 } else { 14.0 };
            self.touch.0 = ease(self.touch.0, x, rate, dt);
            self.lean = ease(self.lean, y, rate, dt);
        }
        let pressed = f32::from(u8::from(held.is_some()));
        self.touch.1 = ease(self.touch.1, pressed, 5.0, dt);
        for ripple in &mut self.ripples {
            ripple.age += dt;
        }
        self.ripples.retain(|ripple| ripple.age < 1.6);
        if let Some((x, _)) = ctx.click {
            self.ripples.truncate(5);
            self.ripples.push(Ripple {
                at: x as f32 / frame.w as f32,
                age: 0.0,
            });
            self.beats.push(0.0);
        }
        self.clock += dt;
        if self.history.is_empty() {
            self.history.resize(MEMORY, [0.0; BANDS]);
        }
        while self.clock >= MEMORY_STEP {
            self.clock -= MEMORY_STEP;
            self.head = (self.head + 1) % MEMORY;
            self.history[self.head] = soften(&self.values);
        }
    }

    /// Random numbers for sparks. They never decide where a shape is.
    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_add(1);
        (hash(self.dice) >> 8 & 0xffff) as f32 / 65_535.0
    }

    /// What moves when nothing plays: a slow swell with a finer one riding on it.
    fn breath(&self, position: f32) -> f32 {
        let t = self.time;
        let slow =
            (position * 5.2 - t * 0.62).sin() * 0.5 + (position * 11.0 + t * 0.41).sin() * 0.3;
        let fine = noise(position * 34.0 + 9.0, t * 0.55) - 0.35;
        (0.17 + slow * 0.11 + fine * 0.15).max(0.02)
    }

    /// Sound, resting motion, pointer and clicks at one place in the spectrum.
    fn level(&self, position: f32) -> f32 {
        let idle = if self.rest > 0.01 {
            self.rest * self.breath(position)
        } else {
            0.0
        };
        (amplitude(&self.values, position) + idle).clamp(0.0, 1.1)
    }

    /// The pointer and clicks, by place across the screen.
    fn push(&self, across: f32) -> f32 {
        let near = (across - self.touch.0) * 8.5;
        let held = self.touch.1 * 0.24 * (-near * near).exp();
        let waves: f32 = self
            .ripples
            .iter()
            .map(|ripple| {
                let front = (across - ripple.at).abs() - ripple.age * 0.75;
                let fade = (1.0 - ripple.age / 1.6).powi(2);
                (-front * front * 260.0).exp() * 0.42 * fade
            })
            .sum();
        held + waves
    }

    /// Bars that meet their reflection in still water. Bass stands in the middle
    /// and the highest notes at both ends.
    fn mirror(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        // A bar is the right half of one cell and the left half of the next, so
        // bars and the gaps between them are all one style to the terminal.
        let bars = ((f.w - 4) / 4).clamp(3, 72);
        let middle = f.w / 2;
        let axis = (f.h as f32 * 0.66).floor() as i32;
        let room = (axis - 2).max(2) as f32;
        let pool = ((f.h - axis - 2).max(1) as f32).min(room * 0.52);

        // Behind the bars, the same music a little later and out of focus.
        for x in 0..f.w {
            let place = ((x - middle) as f32 + 0.5).abs() / (bars * 2) as f32;
            if place >= 1.0 {
                continue;
            }
            let edge = smooth(1.0, 0.80, place);
            let far = (amplitude(&self.haze, place) * 1.16 + self.rest * 0.16) * edge;
            let near = (amplitude(&self.haze, place * 0.94) * 0.72 + self.rest * 0.09) * edge;
            let hill = |sway: f32| noise(place * 6.0 + sway, self.time * 0.16) * 0.10 * edge;
            self.pillar.begin(f);
            let tint = (place * 11.0).round() / 11.0;
            let back = color(ctx, tint, 0.3, 0.09, 2);
            let front = color(ctx, tint, 0.5, 0.16, 1);
            self.pillar
                .fill(axis as f32 - (far + hill(3.0)) * room, axis as f32, back);
            self.pillar
                .fill(axis as f32 - (near + hill(11.0)) * room, axis as f32, front);
            self.pillar.show(f, x);
        }

        let line = 0.20 + ctx.audio.bass * ctx.audio.presence * 0.5 + self.beat * 0.25;
        for x in 0..f.w {
            let place = ((x - middle) as f32 + 0.5).abs() / (f.w as f32 * 0.5);
            let light = ((line * (1.25 - place)).clamp(0.0, 1.0) * 6.0).round() / 6.0;
            if light > 0.05 {
                f.put(x, axis, '─', color(ctx, place * 0.5, light, light, 3));
            }
        }

        for bar in -bars..bars {
            let index = if bar < 0 { -1 - bar } else { bar };
            let place = (index as f32 + 0.5) / bars as f32;
            let x = middle + bar * 2;
            let across = x as f32 / f.w as f32;
            let push = self.push(across);
            let level = (self.level(place) + push).min(1.0);
            let height = (level * room).max(0.5);
            let tint = (place * 11.0).round() / 11.0;
            let light = |row: f32| 0.46 + 0.54 * ((axis as f32 - row) / room).min(1.0).sqrt();
            let half = |f: &mut Frame, row: i32, ink: Ink, left: char, right: char| {
                f.over(x, row, left, ink);
                f.over(x + 1, row, right, ink);
            };
            let (full, part) = (height.floor() as i32, height.fract());
            for up in 1..=full {
                let row = axis - up;
                half(
                    f,
                    row,
                    color(ctx, tint, level, light(row as f32), 0),
                    '▐',
                    '▌',
                );
            }
            let hit = amplitude(&self.hits, place);
            let tip = axis - full - 1;
            if part > 0.25 {
                let glow = (light(tip as f32) + hit).min(1.0);
                let ink = color(ctx, tint, level, glow, 0);
                if part > 0.75 {
                    half(f, tip, ink, '▐', '▌');
                } else {
                    half(f, tip, ink, '▗', '▖');
                }
            }
            let hold = (amplitude(&self.peaks, place) + push).min(1.0) * room;
            if hold > height + 0.8 {
                let row = axis as f32 - hold;
                let (left, right) = if row.fract() < 0.5 {
                    ('▝', '▘')
                } else {
                    ('▗', '▖')
                };
                half(
                    f,
                    row.floor() as i32,
                    color(ctx, tint, level, 1.0, 4),
                    left,
                    right,
                );
            }
            // The water gives back half the height and bends it from row to row.
            let deep = (height * 0.5).min(pool);
            for down in 1..=deep.ceil() as i32 {
                let fade = 1.0 - (down as f32 - 0.5) / (pool + 1.0);
                let wave = (down as f32 * 1.9 - self.time * 2.3).sin();
                let bend = (wave * down as f32 * 0.16 * (0.5 + self.beat)).round() as i32;
                let ink = color(ctx, tint, level, 0.40 * fade * fade + 0.04, 1);
                if down as f32 <= deep + 0.4 {
                    f.over(x + bend, axis + down, '▐', ink);
                    f.over(x + 1 + bend, axis + down, '▌', ink);
                }
            }
            if hit > 0.20 && ctx.dt > 0.0 && self.roll() < hit * ctx.dt * 9.0 {
                let (turn, pace) = (self.roll() - 0.5, self.roll());
                let at = (x as f32 + 1.0, (axis as f32 - height) * 2.0);
                self.sparks
                    .throw(at, (turn * 14.0, -16.0 - pace * 22.0), 0.7 + pace * 0.5);
            }
        }
        self.sparks.fly(ctx.dt, 34.0, 0.9);
        let reach = (bars * 2) as f32;
        self.sparks.draw(f, |spark| {
            let place = (spark.at.0 - middle as f32).abs() / reach;
            color(ctx, place, 0.8, 1.0 - spark.age / spark.life * 0.7, 4)
        });
    }

    /// Three lengths of satin twisting round each other. Light slides across the
    /// cloth as it turns, and the sound pulls it taut.
    fn ribbon(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        const SASHES: usize = 3;
        // Folds of light across one sash, as many as the screen can show.
        let folds_each = (f.h / 4).clamp(5, 11) as usize;
        let margin = (f.w / 24).max(1);
        let span = f.w - margin * 2;
        let middle = f.h as f32 * 0.52;
        let room = (f.h as f32 - 3.0).max(3.0);
        let t = self.time;
        let mut folds = Vec::with_capacity(SASHES * folds_each);
        for x in 0..span {
            let p = x as f32 / (span - 1).max(1) as f32;
            let taper = (p * PI).sin().max(0.0).powf(0.55);
            let push = self.push((margin + x) as f32 / f.w as f32);
            let mut edge = (0.0, 0.0, 0.0);
            folds.clear();
            for sash in 0..SASHES {
                let s = sash as f32;
                let place = [p, 0.04 + p * 0.88, 0.16 + p * 0.80][sash];
                let loud = self.level(place) + push;
                let turn = p * (5.0 + s * 1.5) + s * 2.1 - t * (0.52 - s * 0.16) + loud * 0.9;
                let ride = (p * (9.0 + s * 3.0) - t * (2.3 + s * 0.5) + s * 1.3).sin();
                let drift = (p * (3.2 + s * 0.7) - t * 0.33 + s * 2.4).sin() * 0.17
                    + (p * 1.7 + t * 0.21 + s).sin() * 0.06;
                let center = middle + (drift + ride * loud * 0.13) * room * taper;
                let wide = (0.065 + loud * 0.27 - s * 0.006) * room * taper + 0.35;
                let nearer = (p * 3.1 + t * 0.27 + s * 2.1).sin() * room * 0.10;
                let (sin, cos) = turn.sin_cos();
                // Seen edge on, a sash still has a little thickness.
                let half = wide
                    * if cos < 0.0 {
                        cos.min(-0.10)
                    } else {
                        cos.max(0.10)
                    };
                for fold in 0..folds_each {
                    let v = (fold as f32 + 0.5) / folds_each as f32 * 2.0 - 1.0;
                    // The cloth is curved, so each fold faces its own way.
                    let facing = (turn + v * 0.95 - 0.65).cos();
                    let sheen = facing.max(0.0).powi(9);
                    let weave = if fold % 2 == 0 { 0.035 } else { -0.035 };
                    let depth = nearer + v * wide * sin;
                    let light = 0.19
                        + facing.abs() * 0.40
                        + sheen * 0.52
                        + weave
                        + loud * 0.10
                        + (depth / room * 0.5).clamp(-0.08, 0.08)
                        - if cos < 0.0 { 0.12 } else { 0.0 };
                    let tint = place * 0.90 + s * 0.05 + if cos < 0.0 { 0.07 } else { 0.0 };
                    let (a, b) = (v - 1.0 / folds_each as f32, v + 1.0 / folds_each as f32);
                    let (a, b) = (center + a * half, center + b * half);
                    let tint = (tint * 14.0).round() / 14.0;
                    let ink = color(ctx, tint, loud, light.max(0.10), sash);
                    folds.push((depth, a.min(b), a.max(b), ink));
                }
                edge = (center, wide, place);
            }
            // Where two sashes cross, each fold lies in front or behind by itself.
            folds.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            self.pillar.begin(f);
            for &(_, top, bottom, ink) in &folds {
                self.pillar.fill(top, bottom, ink);
            }
            self.pillar.show(f, margin + x);
            let (center, wide, place) = edge;
            let hit = amplitude(&self.hits, place);
            let calm = self.rest * 0.006;
            if ctx.dt > 0.0 && self.roll() < (hit * 1.4 + calm) * ctx.dt * 5.0 {
                let (side, pace) = (self.roll() - 0.5, self.roll());
                let at = ((margin + x) as f32, (center + side * wide) * 2.0);
                let speed = (4.0 + pace * 9.0, side * 26.0 * (0.4 + hit));
                self.sparks.throw(at, speed, 1.0 + pace);
            }
        }
        self.sparks.fly(ctx.dt, -2.0, 1.3);
        let width = f.w as f32;
        self.sparks.draw(f, |spark| {
            let left = 1.0 - spark.age / spark.life;
            let twinkle = ((spark.age * 9.0 + spark.chance(3) * TAU).sin() * 0.5 + 0.5) * 0.4;
            if left < 0.12 {
                return INK;
            }
            let light = 0.45 + left * 0.4 + twinkle * 0.4;
            color(ctx, spark.at.0 / width, 0.8, light, 4)
        });
    }

    /// A ring of fine spokes around a turning eye. Bass is at the foot and the
    /// highest notes meet at the top. Every beat leaves as a ring.
    fn halo(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let mut raster = std::mem::take(&mut self.raster);
        raster.begin(f);
        let (w, h) = (raster.w, raster.h);
        let center = (w as f32 * 0.5, h as f32 * 0.5);
        if self.polar_size != (w, h) {
            self.polar_size = (w, h);
            self.polar.clear();
            self.polar.extend((0..w * h).map(|i| {
                let dx = (i % w) as f32 + 0.5 - center.0;
                let dy = (i / w) as f32 + 0.5 - center.1;
                // Turns run from the foot, clockwise.
                (dx.hypot(dy), ((-dx).atan2(dy) / TAU).rem_euclid(1.0))
            }));
        }
        let reach = (h as f32 * 0.485).min(w as f32 * 0.47);
        let bass = ctx.audio.bass * ctx.audio.presence;
        let pulse: f32 = self
            .ripples
            .iter()
            .map(|r| (1.0 - r.age / 1.6).powi(3))
            .sum();
        let ring = reach * (0.36 + self.rest * 0.05 + bass * 0.030 + pulse.min(1.0) * 0.03);
        let spokes = ((TAU * ring / 3.9) as usize / 2 * 2).clamp(24, 144);
        let aim = {
            let (x, y) = ((self.touch.0 - 0.5) * w as f32, self.lean * h as f32);
            ((-x).atan2(y) / TAU).rem_euclid(1.0)
        };
        let lengths: Vec<(f32, f32, f32, f32)> = (0..spokes)
            .map(|i| {
                let turn = (i as f32 + 0.5) / spokes as f32;
                let place = 1.0 - (turn * 2.0 - 1.0).abs();
                let apart = (turn - aim + 1.5).rem_euclid(1.0) - 0.5;
                let pull = self.touch.1 * 0.22 * (-apart * apart * 160.0).exp() + pulse * 0.12;
                let open = |level: f32| (level + pull).clamp(0.0, 1.0).powf(0.72);
                let level = open(self.level(place) + self.rest * 0.10);
                let hold = open(amplitude(&self.peaks, place));
                (place, level, ring + 2.0 + level * (reach - ring - 4.0), {
                    ring + 4.0 + hold * (reach - ring - 4.0)
                })
            })
            .collect();
        // Beats travel outward behind everything else.
        let rings: Vec<(f32, f32)> = self
            .beats
            .iter()
            .map(|&age| (ring + age * reach * 0.92, (1.0 - age / 1.5).powi(2) * 0.50))
            .collect();
        let eye = ring * (0.44 + bass * 0.16 + self.beat * 0.05);
        let dots = raster.dots();
        for (dot, &(away, turn)) in dots.iter_mut().zip(&self.polar) {
            if away > reach * 1.42 {
                continue;
            }
            if away > ring {
                let along = turn * spokes as f32;
                let spoke = (along as usize).min(spokes - 1);
                let (place, level, end, hold) = lengths[spoke];
                let pitch = TAU * away / spokes as f32;
                let aside = (along.fract() - 0.5).abs() * pitch;
                if aside < (pitch * 0.34).clamp(0.55, 1.7) {
                    if away < end {
                        let out = ((away - ring) / (reach - ring) * 7.0).floor() / 7.0;
                        *dot = color(ctx, place, level, 0.50 + out * 0.9, 0);
                        continue;
                    }
                    if away > hold && away < hold + 1.5 && hold > end + 2.0 {
                        *dot = color(ctx, place, level, 1.0, 4);
                        continue;
                    }
                }
                if let Some(&(_, light)) = rings.iter().find(|(at, _)| (away - at).abs() < 0.62) {
                    *dot = color(ctx, 0.86, 0.5, light, 3);
                }
            } else if away > ring - 1.9 {
                let place = 1.0 - (turn * 2.0 - 1.0).abs();
                *dot = color(ctx, place, 0.9, 0.62 + self.beat * 0.38, 1);
            } else if away < eye {
                // An iris: fibres around a dark pupil that opens with the bass.
                let pupil = eye * (0.40 + bass * 0.22);
                if away > pupil {
                    let deep = (away - pupil) / (eye - pupil);
                    let fibre = ((turn - self.spin) * 42.0 + deep * 1.6).rem_euclid(1.0);
                    let light = 0.24 + deep * 0.36 + if fibre < 0.45 { 0.22 } else { 0.0 };
                    let light = ((light + self.beat * 0.16) * 8.0).round() / 8.0;
                    *dot = color(ctx, 0.12 + deep * 0.28, 0.7, light, 2);
                } else if away < pupil * 0.20 {
                    *dot = color(ctx, 0.1, 1.0, 0.95, 4);
                }
            } else {
                // Two broken rings turn against each other between eye and spokes.
                let gap = ring - eye;
                for (at, parts, way, fill) in [(0.34, 24.0, 1.0, 0.62), (0.66, 7.0, -1.6, 0.74)] {
                    if (away - eye - gap * at).abs() < 0.66
                        && ((turn + self.spin * way) * parts).rem_euclid(1.0) < fill
                    {
                        *dot = color(ctx, 0.5 + at * 0.4, 0.5, 0.40 + bass * 0.3, 3);
                    }
                }
            }
        }
        raster.show(f);
        self.raster = raster;
        for (spoke, &(place, _, end, _)) in lengths.iter().enumerate() {
            let hit = amplitude(&self.hits, place);
            if hit > 0.24 && ctx.dt > 0.0 && self.roll() < hit * ctx.dt * 4.0 {
                let turn = (spoke as f32 + 0.5) / spokes as f32 * TAU;
                let (sin, cos) = (-turn.sin(), turn.cos());
                let at = ((center.0 + sin * end) * 0.5, (center.1 + cos * end) * 0.5);
                let (pace, life) = (10.0 + self.roll() * 20.0, 0.6 + self.roll() * 0.7);
                self.sparks.throw(at, (sin * pace, cos * pace), life);
            }
        }
        self.sparks.fly(ctx.dt, 0.0, 1.1);
        let middle = (center.0 * 0.5, center.1 * 0.5);
        self.sparks.draw(f, |spark| {
            let (x, y) = (spark.at.0 - middle.0, spark.at.1 - middle.1);
            let turn = ((-x).atan2(y) / TAU).rem_euclid(1.0);
            let left = 1.0 - spark.age / spark.life;
            color(ctx, 1.0 - (turn * 2.0 - 1.0).abs(), 0.8, left, 4)
        });
    }

    /// A landscape made of the last few seconds. Sound rises at the front and
    /// rolls back toward a low sun.
    fn terrain(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let (w, h) = (f.w as f32, f.h as f32);
        let count = ((h * 0.36) as usize).clamp(8, 18);
        let (near, far) = (h - 1.0, h * 0.44);
        let bass = ctx.audio.bass * ctx.audio.presence;

        // Stars, then a sun cut into strips, then the land in front of both.
        for star in 0..(f.w * f.h / 90) as u32 {
            let key = hash(star * 97 + 5);
            let (x, y) = (
                (key & 0xfff) as i32 % f.w,
                (key >> 12 & 0xfff) as i32 % f.h.max(1),
            );
            let wink = (self.time * (0.5 + (key >> 24 & 7) as f32 * 0.2) + star as f32).sin();
            if (y as f32) < far + 1.0 {
                f.dot(
                    x * 2,
                    y * 4 + 2,
                    color(ctx, 0.86, 0.4, 0.34 + wink * 0.14, 3),
                );
            }
        }
        let size = h * (0.255 + bass * 0.028 + self.beat * 0.010);
        let (sun_x, sun_y) = (
            w * 0.5 + (self.touch.0 - 0.5) * self.touch.1 * w * 0.06,
            far - h * 0.02,
        );
        for x in (sun_x - size * 2.0) as i32..=(sun_x + size * 2.0) as i32 {
            let dx = (x as f32 + 0.5 - sun_x) * 0.5;
            let half = (size * size - dx * dx).max(0.0).sqrt();
            if half <= 0.0 {
                continue;
            }
            self.pillar.begin(f);
            let strips = 9;
            for strip in 0..strips {
                let (a, b) = (
                    strip as f32 / strips as f32,
                    (strip + 1) as f32 / strips as f32,
                );
                // The lower the strip, the wider the gap beneath it.
                let gap = smooth(0.35, 1.0, b) * 0.055;
                let (top, low) = (
                    sun_y - size + a * size * 2.0,
                    sun_y - size + (b - gap) * size * 2.0,
                );
                let light = 1.0 - a * 0.52;
                let ink = color(
                    ctx,
                    0.10 + a * 0.35,
                    0.9,
                    light,
                    if strip < 4 { 4 } else { 2 },
                );
                self.pillar
                    .fill(top.max(sun_y - half), low.min(sun_y + half), ink);
            }
            self.pillar.show(f, x);
        }

        let front = soften(&self.values);
        let ridges: Vec<_> = (0..count)
            .map(|ridge| {
                let depth = ridge as f32 / (count - 1) as f32;
                // Even steps on the ground look closer together toward the horizon.
                let base = lerp(near, far, 1.0 - (1.0 - depth).powf(1.7));
                let width = lerp(1.18, 0.60, depth.powf(0.7)) * w;
                let age = (ridge as f32 * (MEMORY as f32 - 4.0) / count as f32
                    + self.clock / MEMORY_STEP)
                    .min(MEMORY as f32 - 2.0);
                let (whole, part) = (age as usize, age.fract());
                let now = &self.history[(self.head + MEMORY - whole) % MEMORY];
                let then = &self.history[(self.head + MEMORY - whole - 1) % MEMORY];
                let bands: [f32; BANDS] = std::array::from_fn(|i| {
                    if ridge == 0 {
                        front[i]
                    } else {
                        lerp(now[i], then[i], part)
                    }
                });
                (base, width, depth, bands)
            })
            .collect();
        let tall = h * 0.42;
        let mut before = vec![f32::MAX; count];
        for x in 0..f.w {
            self.pillar.begin(f);
            let push = self.push((x as f32 + 0.5) / w);
            for (ridge, &(base, width, depth, ref bands)) in ridges.iter().enumerate().rev() {
                let p = (x as f32 + 0.5 - w * 0.5) / width + 0.5;
                if !(0.0..=1.0).contains(&p) {
                    continue;
                }
                // Bass in the middle, so the range peaks where the sun sets.
                let place = (p * 2.0 - 1.0).abs();
                let middle = smooth(1.0, 0.72, place);
                // One landscape, sampled a little further back for each ridge.
                let back = ridge as f32 * 0.30 + self.time * 0.10;
                let hills =
                    noise(p * 12.0 + 3.0, back) * (0.60 + noise(p * 27.0, back * 1.9) * 0.7);
                let level = (amplitude(bands, place * 0.96) * (0.34 + middle * 0.70)
                    + hills * middle * (0.17 + self.rest * 0.26)
                    + push * (1.0 - depth * 0.8))
                    .min(1.15);
                let crest = base - level * tall * (1.0 - depth * 0.52);
                let last = std::mem::replace(&mut before[ridge], crest);
                let last = if (last - crest).abs() < 12.0 {
                    last
                } else {
                    crest
                };
                let light = lerp(1.0, 0.40, depth.powf(0.8));
                let tint = (place * 9.0).round() / 9.0;
                let ink = color(ctx, tint, level, light, ridge / 5);
                // A steep slope is drawn tall enough to meet its neighbour.
                let (top, low) = (crest.min(last), crest.max(last) + lerp(0.30, 0.22, depth));
                // Haze gathers in the distance, so far land is paler than near land.
                let haze = color(ctx, 0.86, 0.3, (depth * 0.15 * 9.0).round() / 9.0, 3);
                let haze = if depth < 0.25 {
                    crate::theme::VOID
                } else {
                    haze
                };
                self.pillar.fill(low, base.max(low) + 2.6, haze);
                self.pillar.fill(top, low, ink);
            }
            self.pillar.show(f, x);
        }
    }
}

/// The same sound rounded off: hills instead of needles.
fn soften(values: &[f32; BANDS]) -> [f32; BANDS] {
    const REACH: i32 = 5;
    std::array::from_fn(|i| {
        let (mut sum, mut total) = (0.0, 0.0);
        for step in -REACH..=REACH {
            // Past the lowest band the picture is mirrored, so mirror it here.
            let at = (i as i32 + step).unsigned_abs() as usize;
            let weight = (-(step * step) as f32 / 9.0).exp();
            sum += values[at.min(BANDS - 1)] * weight;
            total += weight;
        }
        sum / total * 1.35
    })
}

fn amplitude(values: &[f32; BANDS], position: f32) -> f32 {
    let at = position.clamp(0.0, 1.0) * (BANDS - 1) as f32;
    let low = at as usize;
    let high = (low + 1).min(BANDS - 1);
    let t = at.fract();
    let (a, b) = (values[low.saturating_sub(1)], values[low]);
    let (c, d) = (values[high], values[(high + 1).min(BANDS - 1)]);
    let curve =
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
    curve.clamp(0.0, 1.24)
}

fn color(ctx: &SceneFrame<'_>, position: f32, level: f32, light: f32, layer: usize) -> Ink {
    let place = match ctx.config.spectrum_color {
        SpectrumColor::Global => layer as f32 * 0.25,
        SpectrumColor::Single => 0.0,
        SpectrumColor::Amplitude => level,
        SpectrumColor::Frequency | SpectrumColor::Rainbow => position,
    };
    hue(place, light)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Signal, config::Config};

    const STYLES: [SpectrumStyle; 4] = [
        SpectrumStyle::Mirror,
        SpectrumStyle::Ribbon,
        SpectrumStyle::Halo,
        SpectrumStyle::Terrain,
    ];

    fn play(style: SpectrumStyle, seconds: f32, audio: Signal, scene: &mut Spectrum) -> Frame {
        let config = Config {
            spectrum: style,
            ..Config::default()
        };
        let mut frame = Frame::new(150, 40);
        for tick in 0..(seconds * 60.0) as usize {
            frame.clear();
            scene.draw(
                &mut frame,
                &SceneFrame {
                    dt: 1.0 / 60.0,
                    time: tick as f32 / 60.0,
                    config: &config,
                    audio,
                    mouse: None,
                    click: None,
                },
            );
        }
        frame
    }

    #[test]
    fn silence_still_has_a_picture_and_every_style_has_its_own() {
        let frames =
            STYLES.map(|style| play(style, 1.0, Signal::default(), &mut Spectrum::default()));
        for (i, frame) in frames.iter().enumerate() {
            assert!(
                frame.occupied() > 220,
                "{:?} {}",
                STYLES[i],
                frame.occupied()
            );
            assert!(frames[..i].iter().all(|other| !frame.same_cells(other)));
        }
    }

    #[test]
    fn music_grows_every_style_and_silence_calms_it_again() {
        let loud = Signal {
            bands: [0.65; BANDS],
            presence: 1.0,
            bass: 0.65,
            energy: 0.65,
            ..Signal::default()
        };
        for style in STYLES {
            let mut scene = Spectrum::default();
            let playing = play(style, 2.0, loud, &mut scene).occupied();
            let after = play(style, 5.0, Signal::default(), &mut scene).occupied();
            let quiet = play(style, 5.0, Signal::default(), &mut Spectrum::default()).occupied();
            assert!(
                after.abs_diff(quiet) < 90,
                "{style:?}: {after} after, {quiet} before"
            );
            if style != SpectrumStyle::Terrain {
                assert!(
                    playing > quiet * 9 / 8,
                    "{style:?}: {playing} playing, {quiet} quiet"
                );
            }
        }
    }

    #[test]
    fn a_click_travels_through_the_spectrum() {
        let mut scene = Spectrum::default();
        scene.ripples.push(Ripple { at: 0.5, age: 0.2 });
        assert!(scene.push(0.65) > scene.push(0.5) + 0.1);
        scene.ripples[0].age = 0.5;
        assert!(scene.push(0.875) > scene.push(0.65) + 0.1);
    }

    #[test]
    fn terrain_front_follows_the_live_bands_at_once() {
        let config = Config {
            spectrum: SpectrumStyle::Terrain,
            ..Config::default()
        };
        let ctx = SceneFrame {
            config: &config,
            audio: Signal::default(),
            mouse: None,
            click: None,
            dt: 0.0,
            time: 0.0,
        };
        let mut scene = Spectrum {
            history: vec![[0.2; BANDS]; MEMORY],
            ..Spectrum::default()
        };
        let mut first = Frame::new(120, 32);
        let mut second = Frame::new(120, 32);
        scene.terrain(&mut first, &ctx);
        scene.values[BANDS / 2] = 0.9;
        scene.terrain(&mut second, &ctx);
        assert!(!first.same_cells(&second));
    }
}
