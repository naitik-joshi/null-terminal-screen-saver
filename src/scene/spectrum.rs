use std::f32::consts::TAU;

use crate::{
    audio::BANDS,
    config::{Palette, SpectrumStyle},
    terminal::Frame,
    theme::shade,
};

use super::SceneFrame;

#[derive(Default)]
pub struct Spectrum {
    rays: Vec<(f32, f32)>,
    values: [f32; BANDS],
    peaks: [f32; BANDS],
}

impl Spectrum {
    pub fn draw(&mut self, frame: &mut Frame, ctx: &SceneFrame<'_>) {
        let presence = ctx.audio.presence;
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
            if presence < 0.16 {
                self.standby(frame, ctx, top, bottom);
            } else {
                match ctx.config.spectrum {
                    SpectrumStyle::Radial if frame.w >= 32 && bottom - top >= 10 => {
                        self.radial(frame, ctx, top, bottom);
                    }
                    style => self.columns(frame, ctx, top, bottom, style != SpectrumStyle::Bars),
                }
            }
        }
        let tag = if presence >= 0.38 {
            "SPECTRUM / SYSTEM OUTPUT"
        } else {
            "SPECTRUM / AMBIENT MOTION"
        };
        let row = (frame.h - 3).max(0);
        let left = ((frame.w - tag.len() as i32) / 2).max(0);
        frame.text(
            left,
            row,
            tag,
            frame.w - left,
            shade(1, 0.50),
            ctx.config.ascii,
        );
    }

    fn amplitude(values: &[f32; BANDS], position: f32) -> f32 {
        let at = position * (BANDS - 1) as f32;
        let low = at as usize;
        let high = (low + 1).min(BANDS - 1);
        values[low] + (values[high] - values[low]) * at.fract()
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
            let lane = if ctx.config.theme == Palette::Rgb {
                (pos * 4.99) as usize
            } else {
                0
            };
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
                let ink = shade(lane, light);
                let reflection = shade(if lane == 0 { 1 } else { lane }, light * 0.48);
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
        let pulse = ((ctx.time / 8.2).fract() * width as f32) as i32;
        let track = if ctx.config.ascii { '-' } else { '─' };
        let dot = if ctx.config.ascii { '.' } else { '·' };
        let marker = if ctx.config.ascii { '|' } else { '╵' };
        let span = (bottom - top - 1).min(13);
        for i in 0..width {
            let distance = (i - pulse).abs();
            let x = left + i;
            if i % 5 == 0 {
                for y in 1..=span / 2 {
                    if y % 2 == 1 {
                        f.put(x, middle - y, dot, shade(3, 0.12));
                        f.put(x, middle + y, dot, shade(3, 0.08));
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
            let lane = if ctx.config.theme == Palette::Rgb {
                index * 5 / BANDS
            } else {
                usize::from(index >= BANDS / 2)
            };
            for offset in 0..=spread.round() as i32 {
                let r = base + offset as f32;
                let x = center.0 + (ux * r).round() as i32;
                let y = center.1 + (uy * r).round() as i32;
                let cap = offset as f32 >= spread - 0.55;
                let ink = shade(
                    lane,
                    0.28 + pos * 0.16 + offset as f32 / radius * 0.75 + ctx.audio.beat * 0.09,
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
