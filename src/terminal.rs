use std::{
    env,
    io::{self, Stdout, Write},
    panic,
};

use crossterm::{
    QueueableCommand,
    cursor::{Hide, MoveTo, Show},
    event::{DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture},
    execute,
    style::{Color, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{
        self, BeginSynchronizedUpdate, Clear, ClearType, DisableLineWrap, EnableLineWrap,
        EndSynchronizedUpdate, EnterAlternateScreen, LeaveAlternateScreen,
    },
};

use crate::{
    config::safe_char,
    theme::{Colors, INK, fade},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub ink: u8,
}

const BLANK: Cell = Cell {
    glyph: ' ',
    ink: INK,
};

pub struct Frame {
    pub w: i32,
    pub h: i32,
    cells: Vec<Cell>,
}

impl Frame {
    pub fn new(w: u16, h: u16) -> Self {
        let mut frame = Self {
            w: 0,
            h: 0,
            cells: Vec::new(),
        };
        frame.resize(w, h);
        frame
    }

    pub fn resize(&mut self, w: u16, h: u16) {
        self.w = i32::from(w.clamp(1, 512));
        self.h = i32::from(h.clamp(1, 256));
        self.cells.resize((self.w * self.h) as usize, BLANK);
        self.clear();
    }

    #[cfg(test)]
    pub fn occupied(&self) -> usize {
        self.cells.iter().filter(|cell| **cell != BLANK).count()
    }

    pub fn clear(&mut self) {
        self.cells.fill(BLANK);
    }

    pub fn put(&mut self, x: i32, y: i32, glyph: char, ink: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.cells[(y * self.w + x) as usize] = if glyph == ' ' || ink == INK {
                BLANK
            } else {
                Cell { glyph, ink }
            };
        }
    }

    pub fn text(&mut self, x: i32, y: i32, text: &str, width: i32, ink: u8, ascii: bool) {
        let width = width.min(self.w - x).max(0) as usize;
        for (index, glyph) in text
            .chars()
            .filter(|ch| safe_char(*ch))
            .take(width)
            .enumerate()
        {
            let glyph = if ascii && !glyph.is_ascii() {
                '?'
            } else {
                glyph
            };
            self.put(x + index as i32, y, glyph, ink);
        }
    }

    pub fn erase(&mut self, x: i32, y: i32, width: i32, height: i32) {
        for row in y.max(0)..(y + height).min(self.h) {
            let start = (row * self.w + x.clamp(0, self.w)) as usize;
            let end = (row * self.w + (x + width).clamp(0, self.w)) as usize;
            self.cells[start..end].fill(BLANK);
        }
    }

    pub fn copy_from(&mut self, source: &Self) {
        self.cells.copy_from_slice(&source.cells);
    }

    pub fn transition(&mut self, outgoing: &Self, progress: f32) {
        if progress >= 1.0 {
            return;
        }
        let center = (self.h - 1) as f32 / 2.0;
        for (y, row) in self.cells.chunks_exact_mut(self.w as usize).enumerate() {
            let distance = (y as f32 - center).abs() / (center + 1.0);
            let reveal = progress * 1.45 - distance * 0.72;
            for (cell, old) in row.iter_mut().zip(&outgoing.cells[y * self.w as usize..]) {
                if reveal < 0.0 {
                    *cell = *old;
                    cell.ink = fade(cell.ink, 1.0 - progress * 0.7);
                } else if reveal < 0.22 {
                    cell.ink = fade(cell.ink, reveal / 0.22);
                }
                if cell.ink == INK {
                    *cell = BLANK;
                }
            }
        }
    }
}

pub struct Terminal {
    out: Stdout,
    mouse: bool,
    wrap: bool,
    alt: bool,
    paste: bool,
}

impl Terminal {
    pub fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut session = Self {
            out: io::stdout(),
            mouse: false,
            wrap: false,
            alt: false,
            paste: false,
        };
        session.alt = true;
        execute!(session.out, EnterAlternateScreen, Hide)?;
        session.wrap = true;
        execute!(session.out, DisableLineWrap)?;
        if env::var("TERM").as_deref() != Ok("dumb") {
            session.paste = true;
            let _ = execute!(session.out, EnableBracketedPaste);
        }
        Ok(session)
    }

    pub fn mouse(&mut self, wanted: bool) {
        if wanted == self.mouse {
            return;
        }
        self.mouse = wanted;
        if wanted {
            let _ = execute!(self.out, EnableMouseCapture);
        } else {
            let _ = execute!(self.out, DisableMouseCapture);
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.mouse(false);
        if self.paste {
            let _ = execute!(self.out, DisableBracketedPaste);
        }
        if self.wrap {
            let _ = execute!(self.out, EnableLineWrap);
        }
        if self.alt {
            let _ = execute!(self.out, ResetColor, Show, LeaveAlternateScreen);
        }
        let _ = terminal::disable_raw_mode();
    }
}

pub fn run_safely(run: impl FnOnce() -> io::Result<()> + panic::UnwindSafe) -> io::Result<()> {
    // Let destructors restore the terminal before printing any panic message.
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let result = panic::catch_unwind(run);
    panic::set_hook(hook);
    match result {
        Ok(result) => result,
        Err(payload) => {
            let message = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied())
                .unwrap_or("unknown cause");
            Err(io::Error::other(format!("unexpected error: {message}")))
        }
    }
}

pub fn sync_supported() -> bool {
    let term = env::var("TERM").unwrap_or_default();
    let program = env::var("TERM_PROGRAM").unwrap_or_default();
    !term.starts_with("tmux")
        && !term.starts_with("screen")
        && (matches!(program.as_str(), "ghostty" | "WezTerm" | "iTerm.app")
            || term == "xterm-kitty")
}

pub struct Renderer {
    previous: Frame,
    bytes: Vec<u8>,
    invalid: bool,
    sync: bool,
}

impl Renderer {
    pub fn new(w: u16, h: u16) -> Self {
        Self {
            previous: Frame::new(w, h),
            bytes: Vec::with_capacity(32 * 1024),
            invalid: true,
            sync: sync_supported(),
        }
    }

    pub fn resize(&mut self, w: u16, h: u16) {
        self.previous.resize(w, h);
        self.invalid = true;
    }

    pub fn invalidate(&mut self) {
        self.invalid = true;
    }

    pub fn draw(
        &mut self,
        terminal: &mut Terminal,
        frame: &Frame,
        colors: &Colors,
    ) -> io::Result<()> {
        self.bytes.clear();
        if self.sync {
            self.bytes.queue(BeginSynchronizedUpdate)?;
        }
        let start = self.bytes.len();
        let invalidate = self.invalid;
        let mut last_ink = Color::Reset;
        if invalidate {
            self.bytes
                .queue(SetBackgroundColor(colors.background))?
                .queue(Clear(ClearType::All))?;
        }

        let w = frame.w as usize;
        for (y, (next, prev)) in frame
            .cells
            .chunks_exact(w)
            .zip(self.previous.cells.chunks_exact(w))
            .enumerate()
        {
            let mut first = w;
            let mut end = 0;
            let mut changed = 0;
            for x in 0..w {
                if if invalidate {
                    next[x] != BLANK
                } else {
                    next[x] != prev[x]
                } {
                    first = first.min(x);
                    end = x + 1;
                    changed += 1;
                }
            }
            if changed == 0 {
                continue;
            }
            let bulk = changed * 4 >= (end - first) * 3;
            let mut x = first;
            while x < end {
                self.bytes.queue(MoveTo(x as u16, y as u16))?;
                loop {
                    let cell = next[x];
                    if cell.ink != INK {
                        let color = colors.get(cell.ink);
                        if color != last_ink {
                            self.bytes.queue(SetForegroundColor(color))?;
                            last_ink = color;
                        }
                    }
                    let mut utf8 = [0; 4];
                    self.bytes
                        .extend_from_slice(cell.glyph.encode_utf8(&mut utf8).as_bytes());
                    x += 1;
                    if x == end {
                        break;
                    }
                    if !bulk {
                        // Writing a short unchanged gap is cheaper than another cursor move.
                        let resume = (x..(x + 3).min(end)).any(|i| {
                            if invalidate {
                                next[i] != BLANK
                            } else {
                                next[i] != prev[i]
                            }
                        });
                        if !resume {
                            while x < end
                                && (if invalidate {
                                    next[x] == BLANK
                                } else {
                                    next[x] == prev[x]
                                })
                            {
                                x += 1;
                            }
                            break;
                        }
                    }
                }
            }
        }
        if self.sync {
            if self.bytes.len() == start {
                return Ok(());
            }
            self.bytes.queue(EndSynchronizedUpdate)?;
        }
        if !self.bytes.is_empty() {
            let mut out = terminal.out.lock();
            // A partial write could leave a synchronized terminal waiting for its end marker.
            let sent = out.write_all(&self.bytes).and_then(|()| out.flush());
            if sent.is_err() && self.sync {
                let _ = execute!(out, EndSynchronizedUpdate);
            }
            sent?;
        }
        self.previous.copy_from(frame);
        self.invalid = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::shade;

    #[test]
    fn frame_clips_erases_and_resizes() {
        let mut frame = Frame::new(4, 3);
        let bright = shade(0, 1.0);
        frame.put(-1, 0, '*', bright);
        frame.text(2, 1, "A\x1bB中C", 8, bright, false);
        assert_eq!(frame.cells[6].glyph, 'A');
        assert_eq!(frame.cells[7].glyph, 'B');
        frame.erase(3, 1, 3, 3);
        assert_eq!(frame.cells[7], BLANK);
        frame.resize(512, 0);
        assert_eq!(frame.cells.len(), 512);
        assert!(frame.cells.iter().all(|cell| *cell == BLANK));
    }

    #[test]
    fn completed_transition_keeps_the_new_frame() {
        let mut frame = Frame::new(4, 3);
        let old = Frame::new(4, 3);
        frame.put(0, 0, 'X', shade(0, 1.0));
        frame.transition(&old, 1.0);
        assert_eq!(frame.cells[0].glyph, 'X');
    }
}
