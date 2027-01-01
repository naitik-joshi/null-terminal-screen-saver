use std::f32::consts::TAU;

use crate::{
    audio::BANDS,
    config::{SpectrumColor, SpectrumStyle},
    terminal::Frame,
    theme::{Ink, shade},
};

use super::SceneFrame;

#[derive(Clone, Copy, Eq, PartialEq)]
struct RestingLayout {
    size: (i32, i32),
    style: SpectrumStyle,
    color: SpectrumColor,
    top: i32,
    ascii: bool,
}

#[derive(Default)]
pub struct Spectrum {
    halo_size: (i32, i32, i32),
    halo_pixels: Vec<(i32, i32, f32, usize)>,
    rays: Vec<(f32, f32, f32)>,
    values: [f32; BANDS],
    peaks: [f32; BANDS],
    history: Vec<[u8; BANDS]>,
    head: usize,
    history_timer: f32,
    history_at: Option<f32>,
    lit_history: usize,
    resting: Option<(RestingLayout, Frame)>,
}

impl Spectrum {
    pub fn draw(&mut self, frame: &mut Frame, ctx: &SceneFrame<'_>) {
        let presence = ctx.audio.presence;
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        let attack = 1.0 - (-24.0 * ctx.dt).exp();
        let release = 1.0 - (-8.0 * ctx.dt).exp();
        for (index, value) in self.values.iter_mut().enumerate() {
            let source = ctx.audio.bands[index] * (0.68 + intensity * 0.44) * presence;
            let weight = if source >= *value { attack } else { release };
            *value += (source - *value) * weight;
            if source < 0.002 && *value < 0.003 {
                *value = 0.0;
            }
            self.peaks[index] = (self.peaks[index] - ctx.dt * 0.43).max(*value);
        }

        if ctx.config.spectrum == SpectrumStyle::Terrain {
            if self
                .history_at
                .is_none_or(|last| ctx.time < last || ctx.time - last > 0.5)
            {
                self.history.clear();
                self.head = 0;
                self.history_timer = 0.0;
                self.lit_history = 0;
            }
            self.history_at = Some(ctx.time);
            if self.lit_history > 0 || self.values.iter().any(|&v| v >= 1.0 / 255.0) {
                const PERIOD: f32 = 1.0 / 14.0;
                self.history_timer += ctx.dt;
                if self.history_timer >= PERIOD || self.history.is_empty() {
                    self.history_timer %= PERIOD;
                    let values = self
                        .values
                        .map(|value| (value.clamp(0.0, 1.0) * 255.0) as u8);
                    self.lit_history += usize::from(values.iter().any(|&v| v > 0));
                    if self.history.len() < 72 {
                        self.history.push(values);
                    } else {
                        self.lit_history -=
                            usize::from(self.history[self.head].iter().any(|&v| v > 0));
                        self.history[self.head] = values;
                    }
                    self.head = (self.head + 1) % 72;
                }
            }
        } else {
            if self.history_at.take().is_some() {
                self.lit_history = 0;
            }
        }

        let top = if ctx.config.identity.visible && frame.h >= 14 {
            7
        } else {
            2
        };
        let bottom = frame.h - 3;
        if bottom <= top || frame.w <= 7 {
            return;
        }
        let style = ctx.config.spectrum;
        let quiet = self.values.iter().all(|&v| v == 0.0)
            && self.peaks.iter().all(|&v| v == 0.0)
            && self.lit_history == 0
            && ctx.audio.energy * presence <= 0.003;
        let layout = RestingLayout {
            size: (frame.w, frame.h),
            style,
            color: ctx.config.spectrum_color,
            top,
            ascii: ctx.config.ascii,
        };
        if quiet
            && let Some((cached, pixels)) = &self.resting
            && *cached == layout
        {
            frame.copy_from(pixels);
            return;
        }
        match style {
            SpectrumStyle::Halo => self.halo(frame, ctx, top, bottom),
            SpectrumStyle::Ribbon => self.ribbon(frame, ctx, top, bottom),
            SpectrumStyle::Terrain => {
                if self.lit_history == 0 {
                    Self::terrain_grid(frame, ctx, top, bottom);
                } else {
                    self.terrain(frame, ctx, top, bottom);
                }
            }
            SpectrumStyle::Mirror => self.columns(frame, ctx, top, bottom),
        }
        if quiet {
            let (_, pixels) = self
                .resting
                .get_or_insert_with(|| (layout, Frame::new(frame.w as u16, frame.h as u16)));
            if (pixels.w, pixels.h) != layout.size {
                pixels.resize(frame.w as u16, frame.h as u16);
            }
            pixels.copy_from(frame);
            if let Some((cached, _)) = &mut self.resting {
                *cached = layout;
            }
        }
    }

    fn amplitude(values: &[f32; BANDS], position: f32) -> f32 {
        let at = position.clamp(0.0, 1.0) * (BANDS - 1) as f32;
        let low = at as usize;
        let high = (low + 1).min(BANDS - 1);
        let t = at.fract();
        let a = values[low.saturating_sub(1)];
        let b = values[low];
        let c = values[high];
        let d = values[(high + 1).min(BANDS - 1)];
        let curve = b + 0.5
            * t
            * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
        curve.clamp(0.0, 1.24)
    }

    fn columns(&self, f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32) {
        let slots = ((f.w - 6) / 3).clamp(3, 48);
        let stride = ((f.w - 6) / slots).max(1);
        let width = (stride - 1).max(1);
        let start = (f.w - slots * stride) / 2;
        let axis = (top + bottom - 1) / 2;
        let room = (axis - top).max(1);
        let partial = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        let peak = if ctx.config.ascii { '#' } else { '█' };
        let axis_color = shade(1, 0.19);
        for x in (start - 2)..=(f.w - start + 1) {
            f.put(
                x,
                axis,
                if (x - start) % stride == 0 { '+' } else { '-' },
                axis_color,
            );
        }

        for index in 0..slots {
            let pos = index as f32 / (slots - 1) as f32;
            let amplitude = Self::amplitude(&self.values, pos).min(1.0);
            let gain = 0.23 + amplitude * (room as f32 - 0.23);
            let x0 = start + index * stride;
            let hold = (Self::amplitude(&self.peaks, pos).min(1.0) * room as f32).ceil() as i32;
            if hold > 0 && width > 1 {
                f.put(
                    x0 + width / 2,
                    axis - hold,
                    if ctx.config.ascii { '-' } else { '─' },
                    shade(4, 0.80),
                );
            }
            for y in 0..(gain.ceil() as i32) {
                let fraction = (gain - y as f32).clamp(0.0, 1.0);
                let glyph = if fraction >= 1.0 {
                    peak
                } else if ctx.config.ascii {
                    if fraction > 0.55 { '=' } else { '.' }
                } else {
                    partial[(fraction * 7.0).round() as usize]
                };
                let light = 0.32 + y as f32 / room as f32 * 0.59 + amplitude * 0.09;
                let ink = color(ctx, pos, amplitude, light, 0);
                let reflection = color(ctx, pos, amplitude, light * 0.55, 1);
                for offset in 0..width {
                    f.put(x0 + offset, axis - y - 1, glyph, ink);
                    if axis + y + 1 < bottom {
                        f.put(
                            x0 + offset,
                            axis + y + 1,
                            if glyph == peak {
                                glyph
                            } else if ctx.config.ascii {
                                ':'
                            } else {
                                ['▔', '▔', '▔', '▀', '▀', '▀', '█', '█']
                                    [(fraction * 7.0).round() as usize]
                            },
                            reflection,
                        );
                    }
                }
            }
        }
    }

    fn terrain_grid(f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32) {
        let span = (bottom - top) as f32;
        let middle = (f.w - 1) as f32 * 0.5;
        let half_width = f.w as f32 * 0.43;
        let rungs = [0.0, 0.12, 0.27, 0.46, 0.69, 0.98]
            .map(|depth| top * 2 + (span * (1.0 + depth)).floor() as i32);
        let mut previous = [-1; 9];
        for sy in (top * 2 + span as i32)..bottom * 2 {
            let depth = ((sy - top * 2) as f32 / span - 1.0).clamp(0.0, 1.0);
            let width = half_width * (0.35 + depth * 0.65);
            let rung = rungs.contains(&sy);
            let ink = color(ctx, 0.64, 0.0, 0.12 + depth * 0.18, 3);
            for (i, last) in previous.iter_mut().enumerate() {
                let at = (middle + (i as f32 * 0.25 - 1.0) * width).round() as i32;
                let end = if rung && i == 0 {
                    (middle + width).round() as i32
                } else if *last < 0 {
                    at
                } else {
                    at.max(*last)
                };
                let left = if *last < 0 || rung { at } else { at.min(*last) };
                for x in left..=end {
                    if ctx.config.ascii {
                        f.put(x, sy / 2, if rung { '-' } else { '.' }, ink);
                    } else {
                        f.half(x, sy, ink);
                    }
                }
                *last = at;
            }
        }
    }

    fn ribbon(&self, f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32) {
        let margin = (f.w / 12).max(2);
        let span = f.w - margin * 2;
        let middle = (top + bottom) as f32 * 0.51;
        let height = (bottom - top) as f32;
        let mut previous = [middle * 2.0; 3];
        for x in 0..span {
            let pos = x as f32 / (span - 1).max(1) as f32;
            let primary = Self::amplitude(&self.values, pos);
            let body = Self::amplitude(&self.values, 0.11 + pos * 0.72);
            let edge = (pos * std::f32::consts::PI).sin().max(0.0).powf(0.60);
            let drive = (ctx.audio.energy * ctx.audio.presence - 0.003).max(0.0);
            let motion = (pos * 7.8 - ctx.time * 1.6).sin() * drive * 0.065;
            let positions = [
                middle - height * (primary * 0.40 + motion + 0.105) * edge,
                middle + height * (body * 0.32 + motion + 0.097) * edge,
                middle + height * (body * 0.16 - motion - 0.016) * edge,
            ];
            let far = (positions[0].ceil() as i32).max(top);
            let near = (positions[1].floor() as i32).min(bottom - 1);
            for y in far..near {
                if (x + y * 5).rem_euclid(5) == 0 {
                    let ink = color(ctx, pos, primary, 0.14 + primary * 0.16, 3);
                    f.put(margin + x, y, if ctx.config.ascii { '.' } else { '·' }, ink);
                }
            }
            for (layer, &position) in positions.iter().enumerate() {
                let current = (position * 2.0).clamp((top * 2) as f32, (bottom * 2 - 1) as f32);
                let ink = color(
                    ctx,
                    pos,
                    primary,
                    [0.91, 0.59, 0.38][layer] + ctx.audio.beat * drive.min(0.32) * 0.38,
                    [0, 1, 3][layer],
                );
                let first = if x == 0 {
                    current
                } else {
                    current.min(previous[layer])
                }
                .round() as i32;
                let end = if x == 0 {
                    current
                } else {
                    current.max(previous[layer])
                }
                .round() as i32;
                for sub in first..=end {
                    if ctx.config.ascii {
                        f.put(
                            margin + x,
                            sub / 2,
                            if end - first > 2 { '|' } else { '-' },
                            ink,
                        );
                    } else {
                        f.half(margin + x, sub, ink);
                    }
                }
                previous[layer] = current;
            }
        }
    }

    fn terrain(&self, f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32) {
        let len = self.history.len();
        if len == 0 {
            return;
        }
        let newest = (self.head + len - 1) % len;
        let span = (bottom - top) as f32;
        // A recorded ridge keeps its shape as it travels away. Scroll the
        // projection between samples instead of morphing every distant peak.
        let stride = if span < 20.0 { 12 } else { 8 }; // Both divide the 72-sample ring.
        let mut horizon = [i32::MAX; crate::terminal::MAX_COLUMNS];
        for layer in 0usize..=72 / stride {
            let live = layer == 0;
            let age = if live {
                0
            } else {
                newest % stride + (layer - 1) * stride
            };
            if age >= len {
                break;
            }
            let z = if live {
                0.0
            } else {
                (age as f32 + self.history_timer * 14.0) / 72.0
            };
            let bands = self.history[(newest + len - age) % len].map(|v| f32::from(v) / 255.0);
            let scale = 1.0 / (1.0 + 1.45 * z);
            let width = (f.w as f32 * 0.86 * scale).max(2.0) as i32;
            let left = (f.w - width) / 2 - (f.w as f32 * z * 0.045) as i32;
            let base = top as f32 + span * (0.23 + 0.72 * scale.powi(2));
            let mut previous = None;
            for x in 0..width {
                let pos = x as f32 / (width - 1) as f32;
                let amp = Self::amplitude(if live { &self.values } else { &bands }, pos);
                let distance = 1.0 - z;
                let floor = base + (pos - 0.5) * span * scale * 0.055;
                let y = ((floor - span * 0.53 * scale * amp) * 2.0).round() as i32;
                let prev = previous.replace(y).unwrap_or(y);
                let column = left + x;
                let edge = &mut horizon[column as usize];
                let crest = y.min(prev).max(top * 2);
                let slope = (prev - y).clamp(-3, 3) as f32;
                let height = (floor * 2.0) as i32 - crest;
                let bottom_face = if live {
                    crest + height.clamp(0, 4)
                } else {
                    (floor * 2.0) as i32
                };
                let end = bottom_face
                    .max(y.max(prev))
                    .min(*edge - 1)
                    .min(bottom * 2 - 1);
                for sy in crest..=end {
                    let offset = sy - crest;
                    // The foreground follows the live bands. Successively older faces
                    // lose saturation and contrast into the far slope.
                    let light = if live {
                        if offset <= 1 {
                            0.88 + amp * 0.12
                        } else {
                            if offset <= 2 { 0.34 } else { 0.15 }
                        }
                    } else if offset == 0 {
                        0.22 + distance * 0.29
                    } else {
                        0.08 + distance * 0.08 + if slope > 0.0 { 0.07 } else { 0.0 }
                    };
                    let ink = if live || ctx.config.spectrum_color != SpectrumColor::Frequency {
                        color(ctx, pos, amp, light, usize::from(!live))
                    } else {
                        // One cool shadow family unifies the older contours;
                        // use the selected Spectrum accent set for that family.
                        color(ctx, 0.68, 0.0, light, 1)
                    };
                    if ctx.config.ascii {
                        f.put(
                            column,
                            sy / 2,
                            if offset == 0 {
                                '-'
                            } else if live {
                                '|'
                            } else {
                                ':'
                            },
                            ink,
                        );
                    } else {
                        f.half(column, sy, ink);
                    }
                }
                *edge = (*edge).min(y.min(prev));
            }
        }
    }

    fn halo(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32) {
        let radius = ((bottom - top) as f32 * 0.98).min(f.w as f32 * 0.46);
        let inner = radius * 0.45;
        let resting = (radius * 0.10).clamp(0.75, 3.3);
        let reach = (radius - inner - resting).max(0.5);
        if self.halo_size != (f.w, top, bottom) {
            self.halo_size = (f.w, top, bottom);
            let count = (radius * 4.4).round().clamp(80.0, 384.0) as usize;
            self.rays.resize(count, (0.0, 0.0, 0.0));
            self.halo_pixels.clear();
            for sy in top * 2..bottom * 2 {
                let dy = (sy - (top + bottom)) as f32;
                for x in (f.w / 2 - radius.ceil() as i32 - 1)..=(f.w / 2 + radius.ceil() as i32 + 1)
                {
                    let dx = x as f32 - (f.w - 1) as f32 * 0.5;
                    let r = dx.hypot(dy);
                    if r >= inner - 2.0 && r <= radius + 0.6 {
                        let angle = (dy.atan2(dx) / TAU + 1.25).fract();
                        self.halo_pixels
                            .push((x, sy, r, (angle * count as f32) as usize % count));
                    }
                }
            }
        }
        let count = self.rays.len() as f32;
        for (i, ray) in self.rays.iter_mut().enumerate() {
            let freq = ((i as f32 / count) * 2.0 - 1.0).abs();
            *ray = (
                freq,
                Self::amplitude(&self.values, freq).min(1.0) * reach,
                Self::amplitude(&self.peaks, freq).min(1.0) * reach,
            );
        }
        for &(x, sy, r, i) in &self.halo_pixels {
            let (freq, gain, peak) = self.rays[i];
            let amp = resting + gain;
            let d = r - inner;
            let light = if d < -1.0 {
                0.23
            } else if d <= 0.35 {
                0.85
            } else if d <= amp + 0.5 {
                (0.28 + 0.48 * d / amp.max(1.0)) * (amp + 0.85 - d).clamp(0.3, 1.0)
            } else if peak > 0.5 && (d - resting - peak).abs() < 0.54 {
                0.82
            } else {
                continue;
            };
            let light = if d > 1.15 && d < amp + 0.4 && (i / 2).is_multiple_of(3) {
                light * 0.54
            } else {
                light
            };
            let ink = color(
                ctx,
                freq,
                gain / reach.max(1.0),
                light,
                usize::from(d < 0.0),
            );
            if ctx.config.ascii {
                f.put(x, sy / 2, if light > 0.7 { '#' } else { '+' }, ink);
            } else {
                f.half(x, sy, ink);
            }
        }
    }
}

fn color(ctx: &SceneFrame<'_>, position: f32, amplitude: f32, light: f32, lane: usize) -> Ink {
    let tone = match ctx.config.spectrum_color {
        SpectrumColor::Global => lane,
        SpectrumColor::Single => 5,
        SpectrumColor::Amplitude => 5 + (amplitude.clamp(0.0, 1.0) * 4.99) as usize,
        SpectrumColor::Frequency | SpectrumColor::Rainbow => {
            5 + (position.clamp(0.0, 1.0) * 4.99) as usize
        }
    };
    shade(tone, light)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Signal, config::Config};

    #[test]
    fn silent_styles_are_distinct_and_settle_after_playback() {
        let mut resting = Vec::new();
        for style in [
            SpectrumStyle::Mirror,
            SpectrumStyle::Ribbon,
            SpectrumStyle::Halo,
            SpectrumStyle::Terrain,
        ] {
            let config = Config {
                spectrum: style,
                ..Config::default()
            };
            let mut scene = Spectrum::default();
            let mut frame = Frame::new(150, 40);
            let mut ctx = SceneFrame {
                config: &config,
                audio: Signal::default(),
                time: 0.0,
                dt: 0.1,
                mouse: None,
                click: None,
            };
            scene.draw(&mut frame, &ctx);
            assert!(frame.occupied() > 65);
            assert!(resting.iter().all(|other| !frame.same_cells(other)));
            let mut reference = Frame::new(150, 40);
            reference.copy_from(&frame);
            ctx.audio = Signal {
                bands: [0.65; BANDS],
                beat: 0.8,
                energy: 0.65,
                presence: 1.0,
                ..Signal::default()
            };
            for tick in 1..=95 {
                ctx.time = tick as f32 * 0.10;
                if tick == 12 {
                    assert!(!frame.same_cells(&reference));
                    ctx.audio = Signal::default();
                }
                frame.clear();
                scene.draw(&mut frame, &ctx);
            }
            assert!(frame.same_cells(&reference), "{style:?} should settle");
            assert_eq!(scene.lit_history, 0);
            resting.push(reference);
        }
    }

    #[test]
    fn terrain_front_responds_between_history_samples() {
        let config = Config {
            spectrum: SpectrumStyle::Terrain,
            ..Config::default()
        };
        let ctx = SceneFrame {
            config: &config,
            audio: Signal {
                presence: 1.0,
                ..Signal::default()
            },
            mouse: None,
            click: None,
            dt: 0.0,
            time: 0.0,
        };
        let mut spectrum = Spectrum {
            history: vec![[48; BANDS]; 72],
            ..Spectrum::default()
        };
        let mut first = Frame::new(120, 32);
        let mut second = Frame::new(120, 32);
        spectrum.terrain(&mut first, &ctx, 7, 29);
        spectrum.values[BANDS / 2] = 0.9;
        spectrum.terrain(&mut second, &ctx, 7, 29);
        assert!(!first.same_cells(&second));
    }

    #[test]
    fn terrain_keeps_a_fixed_history_and_draws_real_bands() {
        let mut spectrum = Spectrum::default();
        let mut frame = Frame::new(104, 32);
        let config = Config {
            spectrum: SpectrumStyle::Terrain,
            ..Config::default()
        };
        let audio = Signal {
            bands: std::array::from_fn(|i| i as f32 / BANDS as f32),
            presence: 1.0,
            ..Signal::default()
        };
        for update in 0..160 {
            frame.clear();
            spectrum.draw(
                &mut frame,
                &SceneFrame {
                    dt: 0.08,
                    time: update as f32 * 0.08,
                    config: &config,
                    audio,
                    mouse: None,
                    click: None,
                },
            );
        }
        assert_eq!(spectrum.history.len(), 72);
        assert!(frame.occupied() > 200);
    }
}
