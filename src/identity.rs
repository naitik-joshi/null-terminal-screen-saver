use crate::{
    audio::Signal,
    canvas::{Sparks, compose, fit, lerp, smooth},
    config::{Layout, Mode},
    scene::{Exhibit, SceneFrame, hash},
    terminal::{Cell, Frame},
    theme::{INK, Ink, hue, shade},
};

const ATLAS: &[u8] = include_bytes!("identity_atlas.bin");
const GLYPHS: usize = 95;
const MASK_HEIGHT: usize = 55;
const TRACKING: usize = 3;
/// Where the two stray colours of the title sit on the scene's hue circle.
const WARM: f32 = 1.0;
const COOL: f32 = 0.66;

struct Glyph {
    width: usize,
    mask: &'static [u8],
}

impl Glyph {
    fn get(value: u8) -> Self {
        let index = usize::from(value - b' ');
        let width = usize::from(ATLAS[index]);
        let offset = GLYPHS
            + ATLAS[..index]
                .iter()
                .map(|&w| usize::from(w).div_ceil(4) * MASK_HEIGHT)
                .sum::<usize>();
        Self {
            width,
            mask: &ATLAS[offset..offset + width.div_ceil(4) * MASK_HEIGHT],
        }
    }

    fn at(&self, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= MASK_HEIGHT as i32 {
            return 0.0;
        }
        let (x, y) = (x as usize, y as usize);
        let byte = self.mask[y * self.width.div_ceil(4) + x / 4];
        f32::from(byte >> (x % 4 * 2) & 3) / 3.0
    }

    /// First and last rows with anything in them.
    fn rows(&self) -> Option<(usize, usize)> {
        let stride = self.width.div_ceil(4);
        let marked = |&y: &usize| {
            self.mask[y * stride..(y + 1) * stride]
                .iter()
                .any(|&b| b > 0)
        };
        Some((
            (0..MASK_HEIGHT).find(marked)?,
            (0..MASK_HEIGHT).rev().find(marked)?,
        ))
    }

    /// Where the letter itself starts, past any space on its left.
    fn first_column(&self) -> f32 {
        let marked = |&x: &i32| (0..MASK_HEIGHT as i32).any(|y| self.at(x, y) > 0.5);
        (0..self.width as i32).find(marked).unwrap_or(0) as f32
    }

    /// Coverage between the stored pixels, tightened back to a crisp edge.
    fn sample(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x - 0.5, y - 0.5);
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let (tx, ty) = (x - x.floor(), y - y.floor());
        let row = |y| lerp(self.at(ix, y), self.at(ix + 1, y), tx);
        smooth(0.30, 0.70, lerp(row(iy), row(iy + 1), ty))
    }
}

/// A letter of the title for other scenes to draw with, one unit tall.
pub struct Letter {
    glyph: Glyph,
    top: f32,
    tall: f32,
}

impl Letter {
    pub fn new(ch: u8) -> Self {
        let glyph = Glyph::get(ch);
        let (top, bottom) = glyph.rows().unwrap_or((0, MASK_HEIGHT - 1));
        Self {
            glyph,
            top: top as f32,
            tall: (bottom + 1 - top) as f32,
        }
    }

    pub fn width(&self) -> f32 {
        self.glyph.width as f32 / self.tall
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        (0.0..1.0).contains(&y) && self.glyph.sample(x * self.tall, self.top + y * self.tall) > 0.5
    }
}

/// One character cell of the lettering.
struct Piece {
    x: i32,
    y: i32,
    glyph: char,
    /// Whether the glyph itself is lit, or the space around it.
    lit: bool,
    grain: u32,
    /// Distance from its place in the word, and how fast it is moving.
    shift: (f32, f32),
    speed: (f32, f32),
    /// How badly the pointer has upset it. It heals by itself.
    upset: f32,
}

/// What a broken signal shows where a letter should be.
const NOISE: &[u8] = b"01/\\<>[]{}#%&$*+=-|?!";
/// Broken frames are held this long, so a glitch stutters instead of gliding.
const HOLD: f32 = 1.0 / 17.0;
/// Seconds between the waves that take the whole word apart and decode it again.
const CYCLE: f32 = 19.0;

/// The fault in the signal. It comes in bursts, by itself and on every beat.
#[derive(Default)]
struct Fault {
    strength: f32,
    left: f32,
    wait: f32,
    dice: u32,
}

impl Fault {
    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_add(1);
        (hash(self.dice ^ 0x5bd1) >> 8 & 0xffff) as f32 / 65_535.0
    }

    fn strike(&mut self, strength: f32, seconds: f32) {
        self.strength = self.strength.max(strength);
        self.left = self.left.max(seconds);
    }

    fn advance(&mut self, dt: f32) {
        self.left = (self.left - dt).max(0.0);
        if self.left == 0.0 {
            self.strength = 0.0;
        }
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = 1.7 + self.roll() * 3.6;
            let strength = 0.35 + self.roll() * 0.65;
            let seconds = 0.20 + self.roll() * 0.42;
            self.strike(strength, seconds);
        }
    }
}

/// How one row of the word is drawn in this frame.
#[derive(Clone, Copy, Default)]
struct Row {
    slip: i32,
    /// How far the colours have come apart.
    split: i32,
    lift: f32,
    gone: bool,
}

impl Piece {
    fn cell(&self, ink: Ink) -> Cell {
        if self.lit {
            compose(self.glyph, ink, INK)
        } else {
            compose(self.glyph, INK, ink)
        }
    }
}

#[derive(Default)]
pub struct Typography {
    text: String,
    face: Vec<Piece>,
    mirror: Vec<Piece>,
    size: (i32, i32),
    width: i32,
    height: i32,
    depth: i32,
    present: bool,
    loose: bool,
    age: f32,
    last_beat: f32,
    strike: f32,
    struck: u32,
    fault: Fault,
    rows: Vec<Row>,
    /// Patches of the word that read as noise, as x, y, width and height.
    patches: Vec<(i32, i32, i32, i32)>,
    sparks: Sparks,
    pointer: Option<(f32, f32)>,
}

impl Typography {
    fn prepare(&mut self, text: &str, w: i32, h: i32) {
        if self.text == text && self.size == (w, h) {
            return;
        }
        self.text.clear();
        self.text.push_str(text);
        self.size = (w, h);
        self.face.clear();
        self.mirror.clear();
        self.width = 0;
        self.height = 0;
        self.depth = 0;

        if h < 15 || text.is_empty() || !text.bytes().all(|ch| (b' '..=b'~').contains(&ch)) {
            return;
        }
        let source_width = text
            .bytes()
            .map(|ch| usize::from(ATLAS[usize::from(ch - b' ')]) + TRACKING)
            .sum::<usize>()
            - TRACKING;
        let available = (w * 82 / 100).min(w - 6).max(0);
        // Use the rows this word needs, so that it stands right on the line.
        let (top, bottom) = text
            .bytes()
            .filter_map(|ch| Glyph::get(ch).rows())
            .fold((MASK_HEIGHT, 0), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        if top >= bottom {
            return;
        }
        let span = (top as f32, (bottom + 1 - top) as f32);
        let width_per_row = 1.96 * source_width as f32 / span.1;
        let rows = ((h as f32 * 0.46)
            .min(36.0)
            .min(available as f32 / width_per_row)) as i32;
        if rows < 7 {
            return;
        }
        self.height = rows;
        self.depth = rows * 2 / 5;
        self.width = (width_per_row * rows as f32).round() as i32;
        self.face = self.letters(rows, source_width, span, false);
        self.mirror = self.letters(self.depth, source_width, span, true);
    }

    fn letters(
        &self,
        rows: i32,
        source_width: usize,
        span: (f32, f32),
        mirrored: bool,
    ) -> Vec<Piece> {
        let scale = self.width as f32 / source_width as f32;
        let mut pieces = Vec::new();
        let mut start = 0;
        for ch in self.text.bytes() {
            let glyph = Glyph::get(ch);
            // Each letter begins on a whole column, so its stems have clean sides.
            let first = glyph.first_column();
            let left = ((start as f32 + first) * scale).round() as i32;
            let right = left + ((glyph.width as f32 - first) * scale).ceil() as i32;
            for y in 0..rows {
                for x in left..right {
                    let samples: [[f32; 1]; 32] = std::array::from_fn(|i| {
                        let across = (x - left) as f32 + (i % 4) as f32 * 0.25 + 0.125;
                        let down = (y as f32 + (i / 4) as f32 * 0.125 + 0.0625) / rows as f32;
                        let down = if mirrored { 1.0 - down } else { down };
                        [glyph.sample(across / scale + first, span.0 + down * span.1)]
                    });
                    if samples.iter().map(|[lit]| lit).sum::<f32>() < 5.0 {
                        continue;
                    }
                    let (shape, [a], [b]) = fit(&samples);
                    let (glyph, lit) = match (a >= 0.5, b >= 0.5) {
                        (true, true) => ('█', true),
                        (true, false) => (shape, true),
                        (false, true) if shape != '█' => (shape, false),
                        _ => continue,
                    };
                    pieces.push(Piece {
                        x,
                        y,
                        glyph,
                        lit,
                        grain: hash((x * 521 + y * 349) as u32),
                        shift: (0.0, 0.0),
                        speed: (0.0, 0.0),
                        upset: 0.0,
                    });
                }
            }
            start += glyph.width + TRACKING;
        }
        pieces
    }

    pub fn draw(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let id = &ctx.config.identity;
        let title = ctx.config.scene == Mode::Identity;
        if !title || !id.visible {
            self.present = false;
        }
        if !id.visible {
            return;
        }
        if title {
            self.prepare(&id.text, f.w, f.h);
            if self.width > 0 {
                self.stage(f, ctx);
                return;
            }
        }
        label(f, ctx);
    }

    /// The full-size title, standing on a line of light over dark water.
    fn stage(&mut self, f: &mut Frame, ctx: &SceneFrame<'_>) {
        let id = &ctx.config.identity;
        let lines = [
            (id.subtitle.as_str(), shade(4, 0.74)),
            (id.secondary.as_str(), shade(3, 0.62)),
        ];
        let lines = lines.iter().filter(|(line, _)| !line.is_empty());
        let extra = lines.clone().count() as i32;
        let gap = i32::from(extra > 0 && f.h >= 24);
        let height = (self.height + 1 + self.depth + gap + extra).min(f.h);
        let (left, right, top, bottom) = sides(id.layout);
        let x = match (left, right) {
            (true, _) => 2,
            (_, true) => f.w - 2 - self.width,
            _ => (f.w - self.width) / 2,
        }
        .max(2);
        let y = match (top, bottom) {
            (true, _) => 2,
            (_, true) => f.h - height - 1,
            _ => (f.h - height) / 2,
        }
        .max(0);

        self.advance(ctx, (x, y));
        self.corrupt(ctx);
        let floor = y + self.height;
        self.reflect(f, ctx, x, floor + 1);
        self.horizon(f, ctx, x, floor);
        self.letters_at(f, ctx, x, y);
        self.sparks.fly(ctx.dt, 26.0, 1.4);
        self.sparks.draw(f, |spark| {
            let left = 1.0 - spark.age / spark.life;
            hue(
                if spark.chance(1) < 0.5 { WARM } else { COOL },
                0.3 + left * 0.7,
            )
        });
        for (row, (text, ink)) in lines.enumerate() {
            let width = count(text, f.w - 4);
            let x = match (left, right) {
                (true, _) => x,
                (_, true) => x + self.width - width,
                _ => x + (self.width - width) / 2,
            };
            let row = floor + 1 + self.depth + gap + row as i32;
            f.text(x, row, text, width, *ink, ctx.config.ascii);
        }
    }

    fn advance(&mut self, ctx: &SceneFrame<'_>, (x, y): (i32, i32)) {
        let Signal { beat, .. } = ctx.audio;
        let dt = ctx.dt.min(0.05);
        if !self.present {
            // Arrive as noise that decodes into the word.
            self.present = true;
            self.age = 0.0;
            self.strike = 0.0;
            self.pointer = None;
            self.sparks.clear();
            self.fault = Fault {
                wait: 2.6,
                dice: self.fault.dice,
                ..Fault::default()
            };
            self.fault.strike(1.0, 0.7);
            for piece in &mut self.face {
                (piece.shift, piece.speed, piece.upset) = ((0.0, 0.0), (0.0, 0.0), 0.0);
            }
        }
        self.age += dt;
        self.fault.advance(dt);
        self.strike = (self.strike - dt * 2.35).max(0.0);
        if beat > 0.14 && beat > self.last_beat + 0.033 {
            self.strike = self.strike.max((beat * 1.8 + 0.36).min(1.0));
            // Most beats nudge the picture and every fourth one breaks it.
            self.struck = self.struck.wrapping_add(1);
            let hard = if self.struck.is_multiple_of(4) {
                0.95
            } else {
                0.42
            };
            self.fault.strike(beat * hard, 0.08 + beat * hard * 0.24);
        }
        self.last_beat = beat;
        self.touch(ctx, dt, (x, y));

        if let Some((cx, cy)) = ctx.click {
            self.loose = true;
            self.fault.strike(1.0, 0.5);
            let at = (cx as f32, cy as f32 * 2.0);
            self.sparks.burst(at, 46, 70.0, 0.9);
            for piece in &mut self.face {
                let dx = (x + piece.x) as f32 + piece.shift.0 - cx as f32;
                let dy = ((y + piece.y) as f32 + piece.shift.1 - cy as f32) * 2.0;
                let away = dx.hypot(dy).max(1.0);
                let kick =
                    210.0 / (1.0 + away * 0.13) * (0.45 + (piece.grain >> 16 & 255) as f32 / 255.0);
                piece.speed.0 += dx / away * kick;
                piece.speed.1 += dy / away * kick * 0.5;
            }
        }
        if self.loose {
            self.loose = false;
            for piece in &mut self.face {
                // A spring with just enough damping to settle without ringing.
                let stiff = 15.0 + (piece.grain >> 24) as f32 * 0.07;
                let damp = stiff.sqrt() * 1.8;
                piece.speed.0 -= (piece.shift.0 * stiff + piece.speed.0 * damp) * dt;
                piece.speed.1 -= (piece.shift.1 * stiff + piece.speed.1 * damp) * dt;
                piece.shift.0 += piece.speed.0 * dt;
                piece.shift.1 += piece.speed.1 * dt;
                let still = piece.shift.0.abs() < 0.3
                    && piece.shift.1.abs() < 0.3
                    && piece.speed.0.abs() + piece.speed.1.abs() < 1.5;
                if still {
                    piece.shift = (0.0, 0.0);
                    piece.speed = (0.0, 0.0);
                } else {
                    self.loose = true;
                }
            }
        }
    }

    /// The pointer corrupts whatever it passes over, and more the faster it goes.
    fn touch(&mut self, ctx: &SceneFrame<'_>, dt: f32, (x, y): (i32, i32)) {
        let at = ctx.mouse.map(|(mx, my)| ((mx - x) as f32, (my - y) as f32));
        let pace = match (at, self.pointer) {
            (Some(a), Some(b)) => (a.0 - b.0).hypot((a.1 - b.1) * 2.0),
            _ => 0.0,
        };
        let heal = (-dt * 1.9).exp();
        for piece in &mut self.face {
            piece.upset *= heal;
            if let Some((mx, my)) = at {
                let away = (piece.x as f32 - mx).hypot((piece.y as f32 - my) * 2.0);
                let near = (1.0 - away / 11.0).max(0.0);
                let most = (0.34 + pace * 0.28).min(1.0);
                piece.upset = piece.upset.max(near.sqrt() * most);
            }
        }
        self.pointer = at;
    }

    /// Decide what is wrong with the picture in this frame.
    fn corrupt(&mut self, ctx: &SceneFrame<'_>) {
        let step = (ctx.time / HOLD) as u32;
        let roll = |i: u32, shift: u32| {
            (hash(step.wrapping_mul(193) ^ i.wrapping_mul(7_919)) >> shift & 255) as f32 / 255.0
        };
        let strength = self.fault.strength;
        self.rows.clear();
        self.rows.resize(self.height as usize, Row::default());
        // A band rolls down the word the way an old tube loses its hold.
        let roll_at = ((self.age * 0.23).fract() * 1.5 - 0.25) * self.height as f32;
        for (y, row) in self.rows.iter_mut().enumerate() {
            let near = 1.0 - (y as f32 - roll_at).abs() / 1.6;
            row.split = 1;
            if near > 0.0 {
                row.slip = if y % 2 == 0 { 1 } else { 2 };
                (row.split, row.lift) = (2, near * 0.22);
            }
        }
        let slices = if strength > 0.0 {
            // A word a few rows tall is soon gone altogether.
            1 + (strength * (self.height as f32 * 0.35).min(7.0)) as u32
        } else {
            // Even a good signal twitches now and then.
            u32::from(roll(50, 3) < 0.10)
        };
        let reach = if strength > 0.0 {
            (self.width as f32 * 0.085 * strength).max(3.0)
        } else {
            2.4
        };
        let wide = self.width as f32 / 32.0;
        for slice in 0..slices {
            let from = (roll(slice, 0) * self.height as f32) as usize;
            let tall = 1 + (roll(slice, 8) * (1.0 + strength * 3.4)) as usize;
            let slip = ((roll(slice, 16) * 2.0 - 1.0) * reach).round() as i32;
            let rows = from..(from + tall).min(self.height as usize);
            for row in &mut self.rows[rows] {
                row.slip = slip;
                row.split = 1 + (strength * wide).ceil() as i32;
                row.lift = strength * 0.2;
                row.gone = strength > 0.55 && roll(slice, 24) < 0.16 && self.height > 9;
            }
        }
        if strength > 0.0 {
            let apart = 1 + (strength * wide * 0.6 * roll(77, 4)).round() as i32;
            self.rows
                .iter_mut()
                .for_each(|row| row.split = row.split.max(apart));
        }
        // Small patches of the word are always a little unsure of themselves.
        self.patches.clear();
        let slow = (ctx.time * 3.2) as u32;
        let count = 3 + self.width / 60 + (strength * 9.0) as i32;
        for patch in 0..count as u32 {
            let clock = if patch < 4 { slow + patch } else { step };
            let key = hash(clock.wrapping_mul(389) ^ patch.wrapping_mul(104_729));
            let part = |shift: u32| (key >> shift & 255) as f32 / 255.0;
            self.patches.push((
                (part(0) * self.width as f32) as i32,
                (part(8) * self.height as f32) as i32,
                3 + (part(16) * (4.0 + self.width as f32 * 0.05)) as i32,
                1 + (part(24) * 1.8) as i32,
            ));
        }
    }

    /// Whether this piece shows noise instead of its letter, and what.
    fn noise(&self, piece: &Piece, step: u32) -> Option<char> {
        let u = piece.x as f32 / self.width as f32;
        let grain = (piece.grain & 255) as f32 / 255.0;
        // The word decodes from left to right, when it arrives and every so often.
        let wave = self.age % CYCLE;
        let front = if self.age < CYCLE {
            wave * 0.95 - 0.12
        } else {
            wave * 0.72 - 0.12
        };
        let behind = front - u - grain * 0.16;
        let raw = behind < 0.0 && (self.age < CYCLE || behind > -0.10);
        let patched = self
            .patches
            .iter()
            .any(|&(x, y, w, h)| (x..x + w).contains(&piece.x) && (y..y + h).contains(&piece.y));
        let upset = piece.upset > 0.30 && piece.upset > grain * 0.9;
        (raw || patched || upset).then(|| {
            let key = hash(piece.grain ^ step.wrapping_mul(2_083));
            NOISE[key as usize % NOISE.len()] as char
        })
    }

    fn letters_at(&self, f: &mut Frame, ctx: &SceneFrame<'_>, x: i32, y: i32) {
        let (w, h) = (f.w, f.h);
        let inside = |px: i32, py: i32| px >= 2 && px < w - 2 && py >= 0 && py < h;
        let step = (ctx.time / HOLD) as u32;
        let strength = self.fault.strength;
        // Torn lines run out past the letters on both sides.
        if strength > 0.25 {
            for tear in 0..(strength * 6.0) as u32 {
                let key = hash(step.wrapping_mul(521) ^ tear.wrapping_mul(6_151));
                let row = y + (key & 0xff) as i32 % self.height.max(1);
                let long = 6 + (key >> 8 & 0xff) as i32 * self.width / 620;
                let from = x - 6 + (key >> 16 & 0xff) as i32 * self.width / 255;
                let ink = hue(
                    if key >> 24 & 1 == 0 { WARM } else { COOL },
                    0.35 + strength * 0.4,
                );
                for px in from..from + long {
                    if inside(px, row) {
                        f.put(px, row, if key >> 25 & 1 == 0 { '─' } else { '▂' }, ink);
                    }
                }
            }
        }
        // The three colours of the picture never quite line up.
        for piece in &self.face {
            let row = self.rows[piece.y as usize];
            if row.gone || piece.shift != (0.0, 0.0) {
                continue;
            }
            let upset = (piece.upset * 3.0) as i32;
            let (px, py) = (x + piece.x + row.slip, y + piece.y);
            let light = (0.34 + (row.split + upset) as f32 * 0.075).min(0.80);
            for (dx, color) in [(-row.split - upset, WARM), (row.split + upset, COOL)] {
                if inside(px + dx, py) {
                    f.set(px + dx, py, piece.cell(hue(color, light)));
                }
            }
        }
        let sweep = (self.age * 0.17).fract() * 1.9 - 0.35;
        let glow = ctx.audio.bass * 0.14 + self.strike * 0.12;
        let drift = (ctx.time * 2.4) as i32;
        let raw = self.age < 1.4;
        for piece in &self.face {
            let (u, v) = (
                piece.x as f32 / self.width as f32,
                piece.y as f32 / self.height as f32,
            );
            let row = self.rows[piece.y as usize];
            if row.gone {
                continue;
            }
            let (dx, dy) = piece.shift;
            let px = x + piece.x + row.slip + dx.round() as i32;
            let py = y + piece.y + dy.round() as i32;
            if !inside(px, py) {
                continue;
            }
            let band = (1.0 - (u + (0.5 - v) * 0.16 - sweep).abs() * 11.0).max(0.0);
            // Two threads cross in the letters and travel along them slowly.
            let thread = if (piece.x + piece.y * 2 + drift).rem_euclid(8) < 4 {
                0.0
            } else {
                -0.13
            };
            let loose = (dx.hypot(dy * 2.0) / 30.0).min(0.6);
            let light = 0.86 - v * 0.06 + glow + band * 0.26 + row.lift + thread - loose;
            let color = (v * 0.52 + ctx.audio.treble * 0.08).clamp(0.0, 1.0);
            if let Some(glyph) = self.noise(piece, step) {
                // Most of the noise stays dark while the word is still arriving.
                if !raw || piece.grain >> 9 & 3 != 0 {
                    f.set(
                        px,
                        py,
                        Cell {
                            glyph,
                            ink: hue(color, 0.62 + piece.upset * 0.38),
                            paper: hue(color, 0.13),
                        },
                    );
                }
                continue;
            }
            f.set(px, py, piece.cell(hue(color, (light * 9.0).round() / 9.0)));
        }
    }

    fn horizon(&self, f: &mut Frame, ctx: &SceneFrame<'_>, x: i32, y: i32) {
        let reach = (self.width / 7).min(x - 2).max(0);
        let (from, to) = (x - reach, x + self.width + reach);
        let middle = (from + to) as f32 * 0.5;
        let half = (to - from) as f32 * 0.5;
        let sway = (self.age * 0.62).sin() * half * 0.8;
        for col in from..to {
            let edge = 1.0 - ((col as f32 - middle) / half).abs();
            let spot = 1.0 - (col as f32 - middle - sway).abs() / (12.0 + self.strike * 30.0);
            let light = 0.16
                + edge.min(0.3) * 0.5
                + spot.max(0.0) * (0.5 + ctx.audio.bass * 0.3)
                + self.strike * 0.2;
            let light = (light * edge.min(0.12) / 0.12 * 8.0).round() / 8.0;
            if light > 0.0 {
                f.put(col, y, '─', hue(0.22, light));
            }
        }
    }

    fn reflect(&self, f: &mut Frame, ctx: &SceneFrame<'_>, x: i32, y: i32) {
        let settled = smooth(0.5, 1.8, self.age);
        let swell = 0.55 + ctx.audio.bass * 1.9 + self.strike * 1.2;
        for piece in &self.mirror {
            let depth = piece.y as f32 / self.depth as f32;
            let wave = (piece.y as f32 * 1.35 - ctx.time * 2.1).sin() * swell * (0.5 + depth * 1.6);
            let light = (1.0 - depth).powf(1.3) * (0.40 + ctx.audio.bass * 0.22) * settled;
            let above = self.height - 1 - piece.y * self.height / self.depth.max(1);
            let row = self.rows[above.clamp(0, self.height - 1) as usize];
            let px = x + piece.x + wave.round() as i32 + row.slip;
            if light > 0.03 && !row.gone && px >= 2 && px < f.w - 2 {
                let ink = hue(0.30 + depth * 0.25, (light * 12.0).ceil() / 15.0);
                f.set(px, y + piece.y, piece.cell(ink));
            }
        }
    }
}

/// A quiet caption for every other scene.
fn label(f: &mut Frame, ctx: &SceneFrame<'_>) {
    let id = &ctx.config.identity;
    let margin = i32::from(f.w >= 12) * 2;
    let available = f.w - margin * 2;
    let lines = [
        (id.text.as_str(), shade(4, 0.86)),
        (id.subtitle.as_str(), shade(4, 0.56)),
        (id.secondary.as_str(), shade(4, 0.44)),
    ];
    let shown = if f.h >= 6 { 3 } else { 1 };
    let lines = lines
        .iter()
        .take(shown)
        .filter(|(line, _)| !line.is_empty());
    let height = lines.clone().count() as i32;
    let seat = Exhibit::of(ctx.config).map(|exhibit| exhibit.seats().1);
    let layout = match (id.layout, ctx.config.scene) {
        (Layout::Auto, Mode::Records | Mode::Worlds) => seat.unwrap_or_default(),
        (Layout::Auto, Mode::Identity) => Layout::Center,
        // Flames stand on the lower edge, so the name moves out of them.
        (Layout::Auto, Mode::Inferno) => Layout::TopLeft,
        (Layout::Auto, _) => Layout::BottomLeft,
        (manual, _) => manual,
    };
    let (left, right, top, bottom) = sides(layout);
    let y = match (top, bottom) {
        (true, _) => i32::from(f.h >= 5),
        (_, true) => f.h - height - i32::from(f.h >= 8),
        _ => (f.h - height) / 2,
    }
    .max(0);
    for (row, (text, ink)) in lines.enumerate() {
        let width = count(text, available);
        let x = match (left, right) {
            (true, _) => margin,
            (_, true) => f.w - margin - width,
            _ => (f.w - width) / 2,
        };
        f.caption(x, y + row as i32, text, width, *ink, ctx.config.ascii);
    }
}

fn sides(layout: Layout) -> (bool, bool, bool, bool) {
    (
        matches!(layout, Layout::TopLeft | Layout::BottomLeft),
        matches!(layout, Layout::TopRight | Layout::BottomRight),
        matches!(layout, Layout::Top | Layout::TopLeft | Layout::TopRight),
        matches!(
            layout,
            Layout::Bottom | Layout::BottomLeft | Layout::BottomRight
        ),
    )
}

fn count(text: &str, width: i32) -> i32 {
    (text.chars().count() as i32).min(width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn play(w: u16, h: u16, ticks: usize, click: Option<usize>, beat: f32) -> (Typography, Frame) {
        let config = Config {
            scene: Mode::Identity,
            ..Config::default()
        };
        let mut title = Typography::default();
        let mut frame = Frame::new(w, h);
        for tick in 0..ticks {
            frame.clear();
            title.draw(
                &mut frame,
                &SceneFrame {
                    dt: 1.0 / 60.0,
                    time: tick as f32 / 60.0,
                    config: &config,
                    audio: Signal {
                        beat: if tick + 2 > ticks { beat } else { 0.0 },
                        bass: beat,
                        ..Signal::default()
                    },
                    mouse: None,
                    click: (click == Some(tick)).then_some((i32::from(w) / 2, i32::from(h) / 2)),
                },
            );
        }
        (title, frame)
    }

    #[test]
    fn letters_assemble_shatter_and_come_back() {
        for (w, h) in [(80, 24), (150, 40), (211, 49)] {
            let (title, rest) = play(w, h, 260, None, 0.0);
            assert!(title.width > 0 && !title.loose, "{w}x{h} never settled");
            let (broken, frame) = play(w, h, 272, Some(262), 0.0);
            assert!(broken.loose);
            assert!(!frame.same_cells(&rest));
            let (healed, _) = play(w, h, 560, Some(262), 0.0);
            assert!(healed.face.iter().all(|piece| piece.shift == (0.0, 0.0)));
        }
    }

    #[test]
    fn the_signal_breaks_by_itself_and_always_recovers() {
        let mut fault = Fault::default();
        let (mut broken, mut bursts, mut before) = (0, 0, false);
        for _ in 0..60 * 60 {
            fault.advance(1.0 / 60.0);
            let now = fault.strength > 0.0;
            broken += u32::from(now);
            bursts += u32::from(now && !before);
            before = now;
        }
        // A minute holds a good handful of glitches, and is mostly calm.
        assert!((12..30).contains(&bursts), "{bursts} bursts");
        assert!(broken < 60 * 15, "broken for {broken} frames");
    }

    #[test]
    fn nothing_touches_the_side_margins_even_on_a_hard_beat() {
        for (w, h) in [(80, 24), (150, 40), (211, 49)] {
            let (_, frame) = play(w, h, 200, Some(190), 1.0);
            for row in 0..i32::from(h) {
                for col in [0, 1, i32::from(w) - 2, i32::from(w) - 1] {
                    assert!(!frame.marked(col, row), "{w}x{h} at {col},{row}");
                }
            }
        }
    }
}
