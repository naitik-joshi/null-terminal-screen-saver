use std::f32::consts::TAU;

use crate::{
    audio::BANDS,
    config::{SpectrumColor, SpectrumStyle},
    terminal::Frame,
    theme::shade,
};

use super::SceneFrame;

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
}

impl Spectrum {
    pub fn draw(&mut self, frame: &mut Frame, ctx: &SceneFrame<'_>) {
        let presence = ctx.audio.presence;
        if ctx.config.spectrum == SpectrumStyle::Terrain {
            self.history_timer += ctx.dt;
            if self.history_timer >= 1.0 / 14.0 || self.history.is_empty() {
                self.history_timer %= 1.0 / 14.0;
                let values = self
                    .values
                    .map(|value| (value.clamp(0.0, 1.0) * 255.0) as u8);
                if self.history.len() < 72 {
                    self.history.push(values);
                } else {
                    self.history[self.head] = values;
                }
                self.head = (self.head + 1) % 72;
            }
        }
        let intensity = f32::from(ctx.config.intensity) * 0.01;
        for (index, value) in self.values.iter_mut().enumerate() {
            let source = ctx.audio.bands[index] * (0.68 + intensity * 0.44) * presence;
            let speed = if source >= *value { 24.0 } else { 8.0 };
            *value += (source - *value) * (1.0 - (-speed * ctx.dt).exp());
            self.peaks[index] = (self.peaks[index] - ctx.dt * 0.43).max(*value);
        }

        let top = if ctx.config.identity.visible && frame.h >= 14 {
            7
        } else {
            2
        };
        let bottom = frame.h - 3;
        if bottom > top && frame.w > 7 {
            if presence < 0.11 {
                self.standby(frame, ctx, top, bottom);
            } else {
                match ctx.config.spectrum {
                    SpectrumStyle::Halo if frame.w >= 32 && bottom - top >= 10 => {
                        self.halo(frame, ctx, top, bottom);
                    }
                    SpectrumStyle::Ribbon => self.ribbon(frame, ctx, top, bottom),
                    SpectrumStyle::Terrain => self.terrain(frame, ctx, top, bottom),
                    style => self.columns(frame, ctx, top, bottom, style != SpectrumStyle::Bars),
                }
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

    fn columns(&self, f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32, mirror: bool) {
        let slots = ((f.w - 6) / 3).clamp(3, 48);
        let stride = ((f.w - 6) / slots).max(1);
        let width = (stride - 1).max(1);
        let start = (f.w - slots * stride) / 2;
        let axis = if mirror {
            (top + bottom - 1) / 2
        } else {
            bottom - 1
        };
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
            let gain = Self::amplitude(&self.values, pos).min(1.0) * room as f32;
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
                let light = 0.34 + y as f32 / room as f32 * 0.61 + ctx.audio.beat * 0.05;
                let ink = color(ctx, pos, gain / room as f32, light, 0);
                let reflection = color(ctx, pos, gain / room as f32, light * 0.55, 1);
                for offset in 0..width {
                    f.put(x0 + offset, axis - y - 1, glyph, ink);
                    if mirror && axis + y + 1 < bottom {
                        f.put(
                            x0 + offset,
                            axis + y + 1,
                            if glyph == peak {
                                glyph
                            } else if ctx.config.ascii {
                                ':'
                            } else {
                                '▀'
                            },
                            reflection,
                        );
                    }
                }
            }
        }
    }

    fn standby(&self, f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32) {
        let middle = (top + bottom) / 2;
        let width = (f.w * 80 / 100).max(2);
        let left = (f.w - width) / 2;
        let pulse = ((ctx.time / 6.9).fract() * (width + 30) as f32) as i32 - 15;
        let track = if ctx.config.ascii { '-' } else { '─' };
        let dot = if ctx.config.ascii { '.' } else { '·' };
        let marker = if ctx.config.ascii { '|' } else { '╵' };
        let span = (bottom - top - 1).min(19);
        for i in 0..width {
            let distance = (i - pulse).abs();
            let x = left + i;
            if i % 5 == 0 {
                for y in 1..=span / 2 {
                    if y % 2 == 1 {
                        let wash = (1.0 - (distance as f32 + y as f32 * 1.4) / 21.0).max(0.0);
                        f.put(x, middle - y, dot, shade(3, 0.12 + wash * 0.24));
                        f.put(x, middle + y, dot, shade(3, 0.08 + wash * 0.16));
                    }
                }
            }
            let ink = if distance < 8 {
                shade(1, 0.71 - distance as f32 * 0.061)
            } else {
                shade(3, 0.24)
            };
            f.put(x, middle, if distance == 0 { marker } else { track }, ink);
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
            let edge = (pos * std::f32::consts::PI).sin().powf(0.60);
            let motion = (pos * 7.8 - ctx.time * 1.6).sin() * ctx.audio.energy * 0.065;
            let positions = [
                middle - height * (primary * 0.40 + motion + 0.022) * edge,
                middle + height * (body * 0.32 + motion + 0.015) * edge,
                middle + height * (body * 0.16 - motion - 0.025) * edge,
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
                    [0.91, 0.59, 0.38][layer] + ctx.audio.beat * 0.12,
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
        let layers = (span * 0.59).round().clamp(4.0, 16.0) as usize;
        // Front-to-back hidden-line removal keeps each ridge legible. A fixed
        // depth samples fractional history ages as the ring advances at 14 Hz.
        let mut horizon = [i32::MAX; crate::terminal::MAX_COLUMNS];
        for layer in 0..layers {
            let z = layer as f32 / (layers - 1) as f32;
            let age = (z * 65.0 - self.history_timer * 14.0).max(0.0);
            if age.ceil() as usize >= len {
                break;
            }
            let idx = (newest + len - age as usize) % len;
            let older = (idx + len - 1) % len;
            let bands: [f32; BANDS] = std::array::from_fn(|i| {
                let a = self.history[idx][i] as f32;
                (a + (self.history[older][i] as f32 - a) * age.fract()) / 255.0
            });
            let scale = 1.0 / (1.0 + 1.65 * z);
            let width = (f.w as f32 * (0.90 * scale)).max(2.0) as i32;
            let left = (f.w - width) / 2 + (f.w as f32 * z * 0.075) as i32;
            let base = top as f32 + span * (0.18 + 0.80 * scale.powi(2));
            let mut previous = None;
            for x in 0..width {
                let pos = x as f32 / (width - 1) as f32;
                let amp = Self::amplitude(&bands, pos);
                let y = (2.0
                    * (base - span * 0.46 * scale * amp + (pos - 0.5) * scale * span * 0.14))
                    .round() as i32;
                let prev = previous.replace(y).unwrap_or(y);
                let column = left + x;
                let edge = &mut horizon[column as usize];
                let ink = color(
                    ctx,
                    pos,
                    amp,
                    (0.26 + scale * 0.47 + amp * 0.28).min(1.0),
                    if layer < 3 { 0 } else { 1 },
                );
                for sy in y.min(prev).max(top * 2)..=y.max(prev).min(*edge - 1).min(bottom * 2 - 1)
                {
                    if ctx.config.ascii {
                        f.put(
                            column,
                            sy / 2,
                            if y.abs_diff(prev) > 1 { '/' } else { '-' },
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
        let reach = radius - inner - 1.0;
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
            let (freq, amp, peak) = self.rays[i];
            let d = r - inner;
            let light = if d < -1.0 {
                0.23
            } else if d <= 0.35 {
                0.85
            } else if d <= amp + 0.5 {
                (0.28 + 0.48 * d / amp.max(1.0)) * (amp + 0.85 - d).clamp(0.3, 1.0)
            } else if (d - peak).abs() < 0.54 {
                0.82
            } else {
                continue;
            };
            let light = if d > 1.0 && d < amp - 0.7 && i % 3 == 0 {
                light * 0.62
            } else {
                light
            };
            let ink = color(ctx, freq, amp / reach.max(1.0), light, usize::from(d < 0.0));
            if ctx.config.ascii {
                f.put(x, sy / 2, if light > 0.7 { '#' } else { '+' }, ink);
            } else {
                f.half(x, sy, ink);
            }
        }
    }
}

fn color(ctx: &SceneFrame<'_>, position: f32, amplitude: f32, light: f32, lane: usize) -> u8 {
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
                },
            );
        }
        assert_eq!(spectrum.history.len(), 72);
        assert!(frame.occupied() > 200);
    }
}
