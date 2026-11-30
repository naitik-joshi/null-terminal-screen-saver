use std::f32::consts::TAU;

use crate::{
    audio::BANDS,
    config::{SpectrumColor, SpectrumStyle},
    terminal::Frame,
    theme::{INK, shade},
};

use super::SceneFrame;

#[derive(Default)]
pub struct Spectrum {
    rays: Vec<(f32, f32)>,
    values: [f32; BANDS],
    peaks: [f32; BANDS],
    history: Vec<[u8; BANDS]>,
    head: usize,
    history_timer: f32,
}

impl Spectrum {
    pub fn draw(&mut self, frame: &mut Frame, ctx: &SceneFrame<'_>) {
        let presence = ctx.audio.presence;
        if ctx.config.spectrum == SpectrumStyle::Waterfall {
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
                    SpectrumStyle::Radial if frame.w >= 32 && bottom - top >= 10 => {
                        self.radial(frame, ctx, top, bottom);
                    }
                    SpectrumStyle::Ribbon => self.ribbon(frame, ctx, top, bottom),
                    SpectrumStyle::Waterfall => self.waterfall(frame, ctx, top, bottom),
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
                    let glyph = if ctx.config.ascii {
                        if end - first > 2 { '|' } else { '-' }
                    } else if sub % 2 == 0 {
                        '▀'
                    } else {
                        '▄'
                    };
                    f.put(margin + x, sub / 2, glyph, ink);
                }
                previous[layer] = current;
            }
        }
    }

    fn waterfall(&self, f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32) {
        let margin = (f.w / 12).max(2);
        let width = f.w - 2 * margin;
        let depth = (bottom - top).max(1) as usize;
        let len = self.history.len();
        let recent = if len == 72 {
            (self.head + len - 1) % len
        } else {
            len.saturating_sub(1)
        };
        for age in 0..len.min(depth * 2) {
            let values = &self.history[(recent + len - age) % len];
            let direction = 1.0 - age as f32 / (depth * 2).max(1) as f32;
            if age % 2 != 0 {
                continue;
            }
            let older = if age + 1 < len {
                &self.history[(recent + len - age - 1) % len]
            } else {
                &[0; BANDS]
            };
            for x in 0..width {
                let pos = x as f32 / (width - 1).max(1) as f32;
                let band = (pos * (BANDS - 1) as f32).round() as usize;
                let ink = |sample: u8| {
                    let value = f32::from(sample) / 255.0;
                    if value < 0.035 {
                        INK
                    } else {
                        color(
                            ctx,
                            pos,
                            value,
                            (0.26 + value * 0.71) * (0.33 + direction * 0.67),
                            0,
                        )
                    }
                };
                let upper = ink(values[band]);
                let lower = ink(older[band]);
                let y = top + (age / 2) as i32;
                if upper == INK && lower == INK {
                    continue;
                }
                if ctx.config.ascii {
                    f.put(
                        margin + x,
                        y,
                        if values[band] > 127 { '#' } else { ':' },
                        upper.max(lower),
                    );
                } else {
                    f.halves(margin + x, y, upper, lower);
                }
            }
        }
    }

    fn radial(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>, top: i32, bottom: i32) {
        if self.rays.is_empty() {
            self.rays.extend((0..BANDS).map(|i| {
                let (y, x) = (i as f32 * TAU / BANDS as f32 - TAU / 4.0).sin_cos();
                (x * 2.0, y)
            }));
        }
        let center = (f.w / 2, (top + bottom - 1) / 2);
        let radius = ((bottom - top) as f32 * 0.47)
            .min(f.w as f32 * 0.23)
            .min(30.0);
        let base = radius * 0.52;
        let max = radius - base;
        for (index, &(ux, uy)) in self.rays.iter().enumerate() {
            let pos = index as f32 / BANDS as f32;
            let spread = self.values[index].min(1.0) * max;
            for offset in 0..=spread.round() as i32 {
                let r = base + offset as f32;
                let x = center.0 + (ux * r).round() as i32;
                let y = center.1 + (uy * r).round() as i32;
                let cap = offset as f32 >= spread - 0.55;
                let ink = color(
                    ctx,
                    pos,
                    self.values[index],
                    0.28 + pos * 0.16 + offset as f32 / radius * 0.75 + ctx.audio.beat * 0.09,
                    usize::from(index >= BANDS / 2),
                );
                f.put(
                    x,
                    y,
                    if cap {
                        '+'
                    } else if ctx.config.ascii {
                        '.'
                    } else {
                        '·'
                    },
                    ink,
                );
            }
        }
        if radius > 7.0 {
            let light = shade(1, 0.55);
            f.put(center.0, center.1, '+', light);
            for x in [-4, -2, 2, 4] {
                f.put(center.0 + x, center.1, '-', shade(1, 0.23));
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
    fn waterfall_keeps_a_fixed_history_and_draws_real_bands() {
        let mut spectrum = Spectrum::default();
        let mut frame = Frame::new(104, 32);
        let config = Config {
            spectrum: SpectrumStyle::Waterfall,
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
        assert!(frame.occupied() > 800);
    }
}
