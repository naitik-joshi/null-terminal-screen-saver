use std::f32::consts::{PI, TAU};

use crate::{
    audio::BANDS,
    canvas::{ease, lerp, noise, quarters, smooth, strata},
    config::{SpectrumColor, SpectrumStyle},
    terminal::Frame,
    theme::{INK, Ink, hue},
};

use super::SceneFrame;

/// Terrain keeps this many past moments, one for every frame of analysis.
const MEMORY: usize = 64;
const MEMORY_STEP: f32 = 1.0 / 30.0;
const RIDGES: usize = 12;

/// A ring that a click sends outward through the sound.
#[derive(Clone, Copy)]
struct Ripple {
    at: f32,
    age: f32,
}

#[derive(Default)]
pub struct Spectrum {
    values: [f32; BANDS],
    peaks: [f32; BANDS],
    /// 1 in silence, 0 while music plays. Blends the resting motion in.
    rest: f32,
    /// Where the pointer is pushing, along the spectrum, and how hard.
    touch: (f32, f32),
    /// Pointer height, for shapes that lean toward it.
    lean: f32,
    ripples: Vec<Ripple>,
    history: Vec<[f32; BANDS]>,
    head: usize,
    clock: f32,
    time: f32,
    /// Distance and angle of every quarter cell, for Halo.
    polar: Vec<(f32, u16)>,
    polar_size: (i32, i32),
}

impl Spectrum {
    pub fn draw(&mut self, frame: &mut Frame, ctx: &SceneFrame<'_>) {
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
        let gain = (0.68 + f32::from(ctx.config.intensity) * 0.0044) * ctx.audio.presence;
        for (index, value) in self.values.iter_mut().enumerate() {
            let source = ctx.audio.bands[index] * gain;
            *value = ease(
                *value,
                source,
                if source > *value { 26.0 } else { 9.0 },
                ctx.dt,
            );
            self.peaks[index] = (self.peaks[index] - ctx.dt * 0.42).max(*value);
        }
        self.time = ctx.time;
        self.rest = ease(self.rest, 1.0 - ctx.audio.presence.min(1.0), 2.6, ctx.dt);
        if ctx.dt == 0.0 {
            self.rest = 1.0 - ctx.audio.presence.min(1.0);
        }
        let held = ctx.mouse.map(|(x, y)| {
            (
                x as f32 / frame.w.max(2) as f32,
                y as f32 / frame.h.max(2) as f32 - 0.5,
            )
        });
        if let Some((x, y)) = held {
            // Arrive where the pointer is instead of sliding in from elsewhere.
            let rate = if self.touch.1 < 0.05 { 1e3 } else { 14.0 };
            self.touch.0 = ease(self.touch.0, x, rate, ctx.dt);
            self.lean = ease(self.lean, y, rate, ctx.dt);
        }
        self.touch.1 = ease(
            self.touch.1,
            f32::from(u8::from(held.is_some())),
            5.0,
            ctx.dt,
        );
        for ripple in &mut self.ripples {
            ripple.age += ctx.dt;
        }
        self.ripples.retain(|ripple| ripple.age < 1.6);
        if let Some((x, _)) = ctx.click {
            self.ripples.truncate(5);
            self.ripples.push(Ripple {
                at: x as f32 / frame.w as f32,
                age: 0.0,
            });
        }
        self.clock += ctx.dt;
        if self.history.is_empty() {
            self.history.resize(MEMORY, [0.0; BANDS]);
        }
        while self.clock >= MEMORY_STEP {
            self.clock -= MEMORY_STEP;
            self.head = (self.head + 1) % MEMORY;
            self.history[self.head] = self.values;
        }
    }

    /// Sound, resting motion, pointer and clicks at one place in the spectrum.
    fn level(&self, position: f32) -> f32 {
        let breath = (position * 5.2 - self.time * 0.62).sin() * 0.5
            + (position * 11.0 + self.time * 0.41).sin() * 0.3;
        let idle = self.rest * (0.15 + breath * 0.10);
        (amplitude(&self.values, position) + idle + self.push(position)).clamp(0.0, 1.15)
    }

    fn push(&self, position: f32) -> f32 {
        let near = (position - self.touch.0) * 7.5;
        let held = self.touch.1 * 0.26 * (-near * near).exp();
        let waves: f32 = self
            .ripples
            .iter()
            .map(|ripple| {
                let front = (position - ripple.at).abs() - ripple.age * 0.75;
                let fade = (1.0 - ripple.age / 1.6).powi(2);
                (-front * front * 260.0).exp() * 0.42 * fade
            })
            .sum();
        held + waves
    }

    fn mirror(&self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let count = (f.w / 6).clamp(6, 40);
        let stride = ((f.w - 4) / count).max(2);
        let width = stride - 1 - i32::from(stride > 5);
        let left = (f.w - count * stride + stride - width) / 2;
        let axis = (f.h as f32 * 0.62).floor();
        let room = axis - 3.0;
        for index in 0..count {
            let position = index as f32 / (count - 1) as f32;
            let level = self.level(position).min(1.0);
            let height = 0.25 + level * room;
            let hold = amplitude(&self.peaks, position).min(1.0) * room + 0.25;
            let hue = |light| color(ctx, position, level, light, 0);
            let mut layers = Vec::with_capacity(6);
            if hold > height + 0.6 {
                layers.extend([(axis - hold - 0.25, hue(0.88)), (axis - hold, INK)]);
            }
            let top = axis - height;
            layers.push((top, hue(0.98)));
            if height > 0.9 {
                layers.push((top + 0.5, hue(0.74)));
            }
            if height > 4.0 {
                layers.push((axis - height * 0.42, hue(0.58)));
            }
            layers.push((axis, INK));
            let depth = (height * 0.5).min(f.h as f32 - axis - 2.0);
            let pool = [
                (axis + 0.25, hue(0.30)),
                (axis + 0.25 + depth * 0.45, hue(0.16)),
                (axis + 0.25 + depth, INK),
            ];
            for x in left + index * stride..left + index * stride + width {
                strata(f, x, &layers);
                strata(f, x, &pool);
            }
        }
    }

    /// Sheets of silk twisting around one thread. Where they overlap, more
    /// light comes through.
    fn ribbon(&self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        const SHEETS: usize = 4;
        let margin = (f.w / 20).max(1);
        let span = f.w - margin * 2;
        let middle = f.h as f32 * 0.52;
        let room = (f.h as f32 - 4.0).max(3.0);
        let t = self.time;
        for x in 0..span {
            let p = x as f32 / (span - 1).max(1) as f32;
            let taper = (p * PI).sin().max(0.0).powf(0.62);
            let center = middle
                + ((p * 4.3 - t * 0.50).sin() * 0.075 + (p * 2.1 + t * 0.31).sin() * 0.05)
                    * room
                    * taper;
            let level = self.level(p);
            let sheets: [(f32, f32); SHEETS] = std::array::from_fn(|sheet| {
                let s = sheet as f32;
                let place = [p, 0.06 + p * 0.80, 0.22 + p * 0.70, 0.40 + p * 0.58][sheet];
                let loud = self.level(place);
                // The two edges of a sheet cross as it twists.
                let twist = (p * (5.2 + s * 1.3) + s * 1.7 - t * (0.44 - s * 0.19)).sin();
                let swell = (0.055 + loud * 0.30) * room * taper;
                let (a, b) = (
                    center - swell * (0.62 + twist * 0.62),
                    center + swell * (0.62 - twist * 0.52),
                );
                (a.min(b), a.max(b))
            });
            let mut edges: Vec<f32> = sheets.iter().flat_map(|&(a, b)| [a, b]).collect();
            edges.sort_unstable_by(f32::total_cmp);
            let mut layers = Vec::with_capacity(SHEETS * 2 + 2);
            layers.push((edges[0] - 0.30, color(ctx, p, level, 1.0, 0)));
            for pair in edges.windows(2) {
                let at = (pair[0] + pair[1]) * 0.5;
                let covered = sheets.iter().filter(|(a, b)| *a < at && at < *b).count();
                let light = [0.0, 0.24, 0.42, 0.62, 0.84][covered];
                // Shift each depth sideways so hues meet along folds, not in columns.
                let place = p + covered as f32 * 0.035 - 0.07;
                layers.push((pair[0], color(ctx, place, level, light, covered)));
            }
            let last = edges[SHEETS * 2 - 1];
            layers.push((last, color(ctx, p, level, 0.66, 2)));
            layers.push((last + 0.25, INK));
            strata(f, margin + x, &layers);
        }
    }

    /// Nested shells. The innermost moves with the bass, the outermost with the
    /// highest treble.
    fn halo(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        const SHELLS: usize = 7;
        const ANGLES: usize = 360;
        let (cx, cy) = (f.w as f32 * 0.5, f.h as f32);
        if self.polar_size != (f.w, f.h) {
            self.polar_size = (f.w, f.h);
            self.polar.clear();
            for sub_y in 0..f.h * 2 {
                for sub_x in 0..f.w * 2 {
                    let dx = (sub_x as f32 + 0.5) * 0.5 - cx;
                    let dy = sub_y as f32 + 0.5 - cy;
                    let turn = (dx.atan2(-dy) / TAU).rem_euclid(1.0);
                    self.polar
                        .push((dx.hypot(dy), (turn * ANGLES as f32) as u16 % ANGLES as u16));
                }
            }
        }
        let reach = (f.h as f32 * 0.90).min(f.w as f32 * 0.46);
        let t = self.time;
        let toward = (self.touch.0 - 0.5) * 2.0 * cx;
        let aim = (toward.atan2(-self.lean * 2.0 * cy) / TAU).rem_euclid(1.0);
        let pulse: f32 = self
            .ripples
            .iter()
            .map(|r| (1.0 - r.age / 1.6).powi(2) * (r.age * 9.0).sin().max(0.0))
            .sum();
        let mut shells = [[0.0_f32; ANGLES]; SHELLS];
        for (shell, radii) in shells.iter_mut().enumerate() {
            let depth = shell as f32;
            for (i, radius) in radii.iter_mut().enumerate() {
                let turn = i as f32 / ANGLES as f32;
                let fold = ((turn + t * 0.012 * (depth - 2.0)).rem_euclid(1.0) * 2.0 - 1.0).abs();
                let sound = amplitude(&self.values, (depth + fold) / SHELLS as f32);
                let wave = (turn * TAU * (3.0 + depth) + t * (0.5 - depth * 0.17)).sin();
                let apart = (turn - aim + 1.5).rem_euclid(1.0) - 0.5;
                let pull = self.touch.1 * (-apart * apart * 90.0).exp();
                *radius = reach
                    * (0.25
                        + depth * 0.082
                        + sound * (0.20 + depth * 0.065)
                        + wave * (0.008 + self.rest * 0.014)
                        + pull * (0.02 + depth * 0.022)
                        + pulse * (0.03 + depth * 0.012));
            }
        }
        let core = reach * (0.19 + ctx.audio.bass * ctx.audio.presence * 0.07 + pulse * 0.03);
        let inks: [Ink; SHELLS] = std::array::from_fn(|shell| {
            let depth = shell as f32 / (SHELLS - 1) as f32;
            let light = 0.22 + 0.78 * (1.0 - depth).powf(1.3) + ctx.audio.beat * 0.10;
            color(
                ctx,
                depth * 0.78,
                amplitude(&self.values, depth),
                light,
                shell,
            )
        });
        let wide = (f.w * 2) as usize;
        for y in 0..f.h as usize {
            for x in 0..f.w as usize {
                let at = y * 2 * wide + x * 2;
                let inks = [at, at + 1, at + wide, at + wide + 1].map(|i| {
                    let (distance, angle) = self.polar[i];
                    if distance < core {
                        return INK;
                    }
                    (0..SHELLS)
                        .find(|&shell| distance < shells[shell][usize::from(angle)])
                        .map_or(INK, |shell| inks[shell])
                });
                if inks != [INK; 4] {
                    f.set(x as i32, y as i32, quarters(inks));
                }
            }
        }
    }

    /// Ridge lines one behind another. Sound enters at the front and travels
    /// back toward the horizon.
    fn terrain(&self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let h = f.h as f32;
        let (near, far) = (h - 3.0, h * 0.30);
        let ridges: [_; RIDGES] = std::array::from_fn(|ridge| {
            let depth = ridge as f32 / (RIDGES - 1) as f32;
            // Even steps on the ground look closer together toward the horizon.
            let base = lerp(near, far, 1.0 - (1.0 - depth).powf(1.55));
            let width = lerp(0.92, 0.46, depth.powf(0.8)) * f.w as f32;
            let age = (ridge as f32 * 2.6 + self.clock / MEMORY_STEP).min(MEMORY as f32 - 2.0);
            let (whole, part) = (age as usize, age.fract());
            let now = &self.history[(self.head + MEMORY - whole) % MEMORY];
            let then = &self.history[(self.head + MEMORY - whole - 1) % MEMORY];
            let bands: [f32; BANDS] = std::array::from_fn(|i| {
                if ridge == 0 {
                    self.values[i]
                } else {
                    lerp(now[i], then[i], part)
                }
            });
            (base, width, depth, bands)
        });
        let tall = h * 0.34;
        let mut before = [f32::MAX; RIDGES];
        for x in 0..f.w {
            let mut layers = [(h, INK); RIDGES * 2 + 1];
            let mut used = 1;
            let mut horizon = near + 0.3;
            layers[0] = (horizon, INK);
            for (ridge, &(base, width, depth, ref bands)) in ridges.iter().enumerate() {
                let p = (x as f32 + 0.5 - f.w as f32 * 0.5) / width + 0.5;
                if !(0.0..=1.0).contains(&p) {
                    continue;
                }
                let middle = smooth(0.0, 0.30, p) * smooth(1.0, 0.70, p);
                // One landscape, sampled a little further back for each ridge.
                let back = ridge as f32 * 0.34 + self.time * 0.07;
                let hills = noise(p * 7.0 + 3.0, back) * (0.45 + noise(p * 19.0, back * 1.9));
                let level = amplitude(bands, p) * (0.35 + middle * 0.65)
                    + hills * middle * (0.20 + self.rest * 0.42)
                    + self.push(p) * (1.0 - depth * 0.8);
                let crest = base - level * tall * (1.0 - depth * 0.35);
                let climb = (crest - std::mem::replace(&mut before[ridge], crest)).abs();
                if crest < horizon - 0.12 {
                    let light = lerp(1.0, 0.26, depth.powf(0.75));
                    let ink = color(ctx, p, level, light, ridge / 4);
                    // A steep slope is drawn tall enough to meet its neighbour.
                    let thick = lerp(0.34, 0.24, depth).max(if climb < 9.0 { climb } else { 0.0 });
                    if crest + thick < horizon {
                        layers[used] = (crest + thick, INK);
                        used += 1;
                    }
                    layers[used] = (crest, ink);
                    used += 1;
                    horizon = crest;
                }
            }
            layers[..used].reverse();
            if used > 1 {
                strata(f, x, &layers[..used]);
            }
        }
    }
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
                    playing > quiet * 5 / 4,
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
