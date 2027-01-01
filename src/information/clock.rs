use std::{f32::consts::TAU, time::Duration};

use crate::{
    config::{ClockStyle, Config},
    terminal::Frame,
    theme::shade,
};

pub const FLIP_TIME: Duration = Duration::from_millis(270);

const DIGITS: [u16; 11] = [
    0b111_101_101_101_111,
    0b010_110_010_010_111,
    0b111_001_111_100_111,
    0b111_001_111_001_111,
    0b101_101_111_001_001,
    0b111_100_111_001_111,
    0b111_100_111_101_111,
    0b111_001_001_010_010,
    0b111_101_111_101_111,
    0b111_101_111_001_111,
    0b000_010_000_010_000,
];
const SEGMENTS: [u8; 10] = [
    0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111,
    0b111_1111, 0b110_1111,
];

pub fn fit(style: ClockStyle, time: &str, w: i32, h: i32) -> (ClockStyle, (i32, i32)) {
    if style == ClockStyle::Analog && w >= 24 && h >= 17 {
        let radius = (h / 10).clamp(3, 6);
        return (style, (radius * 4 + 1, radius * 2 + 2));
    }
    let (digits, meridiem) = time.split_once(' ').unwrap_or((time, ""));
    let stride = stride(style);
    let width = digits.len() as i32 * stride - 1 + 3 * i32::from(!meridiem.is_empty());
    if matches!(style, ClockStyle::Compact | ClockStyle::Analog) || w < width + 4 || h < 13 {
        (ClockStyle::Compact, ((time.len() as i32).min(w), 1))
    } else {
        (style, (width, 5))
    }
}

fn stride(style: ClockStyle) -> i32 {
    if style == ClockStyle::RetroDigital {
        6
    } else if style == ClockStyle::Flip {
        5
    } else {
        4
    }
}

pub fn digital(
    f: &mut Frame,
    (x, y): (i32, i32),
    time: &str,
    style: ClockStyle,
    ascii: bool,
    flip: Option<(&str, f32)>,
) {
    let (digits, suffix) = time.split_once(' ').unwrap_or((time, ""));
    let stride = stride(style);
    let text = shade(4, 0.93);
    for (index, digit) in digits.bytes().enumerate() {
        let left = x + index as i32 * stride;
        if style == ClockStyle::RetroDigital {
            segments(f, (left, y), digit, ascii);
            continue;
        }
        let previous = flip.and_then(|(prev, progress)| {
            prev.as_bytes()
                .get(index)
                .copied()
                .filter(|old| old.is_ascii_digit() && *old != digit)
                .map(|old| (old, progress))
        });
        let active = if style == ClockStyle::Flip && digit != b':' {
            previous
        } else {
            None
        };
        let at = |ch: u8| {
            DIGITS[if ch == b':' {
                10
            } else {
                usize::from(ch - b'0')
            }]
        };
        for row in 0..5 {
            let pivot = active.is_some_and(|(_, p)| (p - 0.5).abs() < 0.17 && row == 2);
            let current = if let Some((old, p)) = active {
                if (row >= 2 && p < 0.65) || p < 0.21 {
                    old
                } else {
                    digit
                }
            } else {
                digit
            };
            let bits = at(current);
            for col in 0..3 {
                let present = bits & (1 << (14 - row * 3 - col)) != 0;
                if style == ClockStyle::Flip && digit != b':' && (!present || pivot) {
                    let track = if ascii {
                        '-'
                    } else if row == 2 {
                        '─'
                    } else {
                        '█'
                    };
                    f.put(
                        left + col,
                        y + row,
                        track,
                        shade(3, if row == 2 { 0.32 } else { 0.09 }),
                    );
                } else if present {
                    let glyph = match (style, ascii) {
                        (ClockStyle::Outline, true) => '+',
                        (ClockStyle::Outline, false) if row == 0 || row == 4 => {
                            if col == 1 {
                                '─'
                            } else if row == 0 {
                                if col == 0 { '╭' } else { '╮' }
                            } else if col == 0 {
                                '╰'
                            } else {
                                '╯'
                            }
                        }
                        (ClockStyle::Outline, false) if col == 1 && digit == b':' => '·',
                        (ClockStyle::Outline, false) if col == 1 => '─',
                        (ClockStyle::Outline, false) => '│',
                        (ClockStyle::Flip, false) if row == 2 && digit != b':' => '▀',
                        (_, true) => '#',
                        _ => '█',
                    };
                    let ink = if style == ClockStyle::Flip && row > 2 {
                        shade(0, 0.84)
                    } else {
                        text
                    };
                    f.put(left + col, y + row, glyph, ink);
                }
            }
        }
    }
    f.text(
        x + digits.len() as i32 * stride,
        y + 4,
        suffix,
        2,
        text,
        ascii,
    );
}

fn segments(f: &mut Frame, (x, y): (i32, i32), digit: u8, ascii: bool) {
    let lit = shade(0, 0.94);
    let ghost = shade(3, 0.13);
    let line = if ascii { '-' } else { '━' };
    let wall = if ascii { '|' } else { '┃' };
    if digit == b':' {
        for row in [1, 3] {
            f.put(x + 2, y + row, if ascii { ':' } else { '◆' }, lit);
        }
        return;
    }
    let mask = SEGMENTS[usize::from(digit - b'0')];
    for (bit, row) in [(0, 0), (6, 2), (3, 4)] {
        let ink = if mask & (1 << bit) != 0 { lit } else { ghost };
        for col in 1..=3 {
            f.put(x + col, y + row, line, ink);
        }
    }
    for (bit, col, row) in [(1, 4, 1), (2, 4, 3), (4, 0, 3), (5, 0, 1)] {
        f.put(
            x + col,
            y + row,
            wall,
            if mask & (1 << bit) != 0 { lit } else { ghost },
        );
    }
}

pub fn hands(hour: u32, minute: u32, second: u32) -> [(f32, f32); 3] {
    [
        (hour % 12) as f32 / 12.0 + minute as f32 / 720.0,
        minute as f32 / 60.0 + second as f32 / 3600.0,
        second as f32 / 60.0,
    ]
    .map(|turn| {
        let (sx, cy) = (TAU * turn).sin_cos();
        (sx, -cy)
    })
}

pub fn analog(
    f: &mut Frame,
    (x, y): (i32, i32),
    (w, h): (i32, i32),
    hands: &[(f32, f32); 3],
    config: &Config,
) {
    const MARKS: [(f32, f32); 12] = [
        (0.0, -1.0),
        (0.5, -0.866),
        (0.866, -0.5),
        (1.0, 0.0),
        (0.866, 0.5),
        (0.5, 0.866),
        (0.0, 1.0),
        (-0.5, 0.866),
        (-0.866, 0.5),
        (-1.0, 0.0),
        (-0.866, -0.5),
        (-0.5, -0.866),
    ];
    let (rx, ry) = ((w / 2) as f32, (h / 2) as f32);
    let axis = (x + w / 2, y + h / 2);
    for (index, &(mx, my)) in MARKS.iter().enumerate() {
        let cardinal = index % 3 == 0;
        let glyph = if cardinal {
            if config.ascii { '+' } else { '◆' }
        } else {
            if config.ascii { '.' } else { '·' }
        };
        f.put(
            axis.0 + (mx * rx).round() as i32,
            axis.1 + (my * ry).round() as i32,
            glyph,
            shade(
                if cardinal { 0 } else { 3 },
                if cardinal { 0.82 } else { 0.54 },
            ),
        );
    }
    let mut masks = [[0_u8; 25]; 13];
    let mut inks = [[0_u16; 25]; 13];
    let count = if config.clock_seconds { 3 } else { 2 };
    for index in (0..count).rev() {
        let fraction = [0.46, 0.72, 0.83][index];
        let (dx, dy) = hands[index];
        let steps = (rx * fraction * 4.0).ceil() as usize;
        let ink = shade([4, 1, 2][index], [0.93, 0.80, 0.65][index]);
        for step in 1..=steps {
            let t = step as f32 / steps as f32 * fraction;
            let col = ((rx + dx * rx * t + 0.5) * 2.0) as usize;
            let row = ((ry + dy * ry * t + 0.5) * 4.0) as usize;
            const DOTS: [[u8; 4]; 2] = [[1, 2, 4, 64], [8, 16, 32, 128]];
            masks[row / 4][col / 2] |= DOTS[col % 2][row % 4];
            inks[row / 4][col / 2] = ink;
        }
    }
    for (row, line) in masks.iter().enumerate().take(h as usize) {
        for (col, &mask) in line.iter().enumerate().take(w as usize) {
            if mask != 0 {
                let glyph = if config.ascii {
                    '+'
                } else {
                    char::from_u32(0x2800 + u32::from(mask)).unwrap_or('+')
                };
                f.put(x + col as i32, y + row as i32, glyph, inks[row][col]);
            }
        }
    }
    f.put(
        axis.0,
        axis.1,
        if config.ascii { '*' } else { '•' },
        shade(4, 1.0),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_face_falls_back_on_small_grids() {
        for style in [
            ClockStyle::Analog,
            ClockStyle::Flip,
            ClockStyle::RetroDigital,
            ClockStyle::Outline,
        ] {
            assert_eq!(fit(style, "22:00:15", 15, 7).0, ClockStyle::Compact);
            assert_eq!(fit(style, "22:00:15", 104, 32).0, style);
        }
    }

    #[test]
    fn analog_hands_follow_wall_time() {
        let directions = hands(3, 15, 30);
        assert!(directions[0].0 > 0.99 && directions[1].0 > 0.99);
        assert!(directions[2].0.abs() < 0.01 && directions[2].1 > 0.99);
    }
}
