use std::{
    env, fmt, io, panic,
    time::{Duration, Instant},
};

use crossterm::{
    Command,
    cursor::{Hide, MoveTo, Show},
    event::{DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture},
    style::ResetColor,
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
        self.w = i32::from(w.clamp(1, MAX_COLUMNS as u16));
        self.h = i32::from(h.clamp(1, MAX_ROWS));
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
    output: Output,
    wanted_mouse: bool,
    sent_mouse: Option<bool>,
    paste: bool,
    #[cfg(windows)]
    _output_mode: OutputMode,
}

impl Terminal {
    pub fn enter() -> io::Result<Self> {
        #[cfg(windows)]
        let output_mode = OutputMode::enable()?;
        let output = Output::open()?;
        terminal::enable_raw_mode()?;
        let session = Self {
            output,
            wanted_mouse: false,
            sent_mouse: Some(false),
            paste: env::var("TERM").as_deref() != Ok("dumb"),
            #[cfg(windows)]
            _output_mode: output_mode,
        };
        let mut enter = Vec::with_capacity(40);
        append_ansi(&mut enter, EnterAlternateScreen);
        append_ansi(&mut enter, Hide);
        append_ansi(&mut enter, DisableLineWrap);
        if session.paste {
            append_ansi(&mut enter, EnableBracketedPaste);
        }
        session
            .output
            .complete(&enter, Duration::from_millis(220))?;
        Ok(session)
    }

    pub fn mouse(&mut self, wanted: bool) {
        self.wanted_mouse = wanted;
    }

    fn encode_mouse(&mut self, bytes: &mut Vec<u8>) {
        if self.sent_mouse != Some(self.wanted_mouse) {
            if self.wanted_mouse {
                append_ansi(bytes, EnableMouseCapture);
            } else {
                append_ansi(bytes, DisableMouseCapture);
            }
            self.sent_mouse = Some(self.wanted_mouse);
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        // CAN discards an escape sequence that may have been cut short by an aborted frame.
        let mut restore = vec![0x18];
        if sync_supported() {
            append_ansi(&mut restore, EndSynchronizedUpdate);
        }
        append_ansi(&mut restore, DisableMouseCapture);
        if self.paste {
            append_ansi(&mut restore, DisableBracketedPaste);
        }
        append_ansi(&mut restore, EnableLineWrap);
        append_ansi(&mut restore, ResetColor);
        append_ansi(&mut restore, Show);
        append_ansi(&mut restore, LeaveAlternateScreen);
        if self
            .output
            .complete(&restore, Duration::from_millis(100))
            .is_err()
        {
            #[cfg(unix)]
            {
                self.output.discard();
                let _ = self.output.complete(&restore, Duration::from_millis(45));
            }
        }
    }
}

#[cfg(unix)]
struct Output {
    file: Option<std::fs::File>,
    original_flags: Option<libc::c_int>,
}

#[cfg(unix)]
impl Output {
    fn open() -> io::Result<Self> {
        use std::{
            ffi::CStr,
            os::unix::{ffi::OsStrExt, fs::OpenOptionsExt},
        };
        let mut path = [0; 1024];
        // Reopening this PTY keeps its nonblocking flag independent of the shell's descriptors.
        if unsafe { libc::ttyname_r(libc::STDOUT_FILENO, path.as_mut_ptr(), path.len()) } == 0 {
            let name = unsafe { CStr::from_ptr(path.as_ptr()) };
            let path = std::path::Path::new(std::ffi::OsStr::from_bytes(name.to_bytes()));
            if let Ok(file) = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
                .open(path)
            {
                return Ok(Self {
                    file: Some(file),
                    original_flags: None,
                });
            }
        }
        // Some sandboxes expose an inherited PTY handle and forbid reopening its path.
        let flags = unsafe { libc::fcntl(libc::STDOUT_FILENO, libc::F_GETFL) };
        if flags == -1
            || unsafe { libc::fcntl(libc::STDOUT_FILENO, libc::F_SETFL, flags | libc::O_NONBLOCK) }
                == -1
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            file: None,
            original_flags: Some(flags),
        })
    }

    fn fd(&self) -> libc::c_int {
        use std::os::fd::AsRawFd;
        self.file
            .as_ref()
            .map_or(libc::STDOUT_FILENO, AsRawFd::as_raw_fd)
    }

    fn write(&self, bytes: &[u8]) -> io::Result<usize> {
        let written = unsafe { libc::write(self.fd(), bytes.as_ptr().cast(), bytes.len()) };
        if written >= 0 {
            return Ok(written as usize);
        }
        let error = io::Error::last_os_error();
        if matches!(
            error.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
        ) {
            Ok(0)
        } else {
            Err(error)
        }
    }

    fn discard(&self) {
        // At shutdown only, drop stalled animation bytes to make room for the restore sequences.
        let _ = unsafe { libc::tcflush(self.fd(), libc::TCOFLUSH) };
    }
}

#[cfg(unix)]
impl Drop for Output {
    fn drop(&mut self) {
        if let Some(flags) = self.original_flags {
            let _ = unsafe { libc::fcntl(libc::STDOUT_FILENO, libc::F_SETFL, flags) };
        }
    }
}

#[cfg(windows)]
struct Output;

#[cfg(windows)]
impl Output {
    fn open() -> io::Result<Self> {
        Ok(Self)
    }

    fn write(&self, bytes: &[u8]) -> io::Result<usize> {
        use std::io::Write as _;
        let mut out = io::stdout().lock();
        let n = out.write(bytes)?;
        out.flush()?;
        Ok(n)
    }
}

impl Output {
    fn complete(&self, mut bytes: &[u8], limit: Duration) -> io::Result<()> {
        let until = Instant::now() + limit;
        while !bytes.is_empty() {
            let count = self.write(bytes)?;
            bytes = &bytes[count..];
            if count == 0 {
                if Instant::now() >= until {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "terminal output stalled",
                    ));
                }
                std::thread::sleep(Duration::from_millis(4));
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
struct OutputMode(Option<(crossterm_winapi::ConsoleMode, u32)>);

#[cfg(windows)]
impl OutputMode {
    fn enable() -> io::Result<Self> {
        use crossterm_winapi::{ConsoleMode, Handle};
        let previous = Handle::current_out_handle().ok().and_then(|handle| {
            let mode = ConsoleMode::from(handle);
            let bits = mode.mode().ok()?;
            Some((mode, bits))
        });
        let guard = Self(previous);
        if crossterm::ansi_support::supports_ansi() {
            Ok(guard)
        } else {
            Err(io::Error::other(
                "this animation needs a VT-compatible console such as Windows Terminal",
            ))
        }
    }
}

#[cfg(windows)]
impl Drop for OutputMode {
    fn drop(&mut self) {
        if let Some((mode, bits)) = &self.0 {
            let _ = mode.set_mode(*bits);
        }
    }
}

struct AnsiBytes<'a>(&'a mut Vec<u8>);

impl fmt::Write for AnsiBytes<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

fn append_ansi(bytes: &mut Vec<u8>, command: impl Command) {
    command
        .write_ansi(&mut AnsiBytes(bytes))
        .expect("encoding into a byte buffer");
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

const MAX_COLUMNS: usize = 240;
const MAX_ROWS: u16 = 90;
const OUTPUT_CHUNK: usize = 8 * 1024;
const OUTPUT_BURST: f64 = 24.0 * 1024.0;
const RETRY: Duration = Duration::from_millis(8);

pub fn viewport_origin(w: u16, h: u16) -> (u16, u16) {
    (
        w.saturating_sub(MAX_COLUMNS as u16) / 2,
        h.saturating_sub(MAX_ROWS) / 2,
    )
}

pub struct Renderer {
    previous: Frame,
    bytes: Vec<u8>,
    invalid: bool,
    sync: bool,
    last_ink: u8,
    offset: usize,
    recover: bool,
    origin: (u16, u16),
    next_output: Instant,
    bytes_per_second: u64,
    credit: f64,
    credit_at: Instant,
}

impl Renderer {
    pub fn new(w: u16, h: u16) -> Self {
        Self {
            previous: Frame::new(w, h),
            bytes: Vec::with_capacity(32 * 1024),
            invalid: true,
            sync: sync_supported(),
            last_ink: INK,
            offset: 0,
            recover: false,
            origin: viewport_origin(w, h),
            next_output: Instant::now(),
            bytes_per_second: output_budget(w, h),
            credit: OUTPUT_BURST,
            credit_at: Instant::now(),
        }
    }

    pub fn cancel_pending(&mut self) {
        if self.offset < self.bytes.len() {
            self.recover |= self.offset > 0;
            self.bytes.clear();
            self.offset = 0;
            self.invalid = true;
        }
    }

    pub fn resize(&mut self, w: u16, h: u16) {
        self.cancel_pending();
        self.previous.resize(w, h);
        self.origin = viewport_origin(w, h);
        self.bytes_per_second = output_budget(w, h);
        self.invalid = true;
    }

    pub fn invalidate(&mut self) {
        self.cancel_pending();
        self.invalid = true;
    }

    pub fn ready(
        &mut self,
        terminal: &Terminal,
        now: Instant,
        immediate: bool,
    ) -> io::Result<bool> {
        self.pump(terminal, now)?;
        Ok(self.offset == self.bytes.len() && (immediate || now >= self.next_output))
    }

    pub fn deadline(&self, draw: Instant, now: Instant, immediate: bool) -> Instant {
        if self.offset < self.bytes.len() {
            let retry = now + RETRY;
            if draw <= now { retry } else { draw.min(retry) }
        } else if immediate {
            draw
        } else {
            draw.max(self.next_output)
        }
    }

    fn pump(&mut self, terminal: &Terminal, now: Instant) -> io::Result<()> {
        let remaining = self.bytes.len() - self.offset;
        if remaining == 0 {
            return Ok(());
        }
        let refill = now.saturating_duration_since(self.credit_at).as_secs_f64();
        self.credit = (self.credit + refill * self.bytes_per_second as f64).min(OUTPUT_BURST);
        self.credit_at = now;
        let count = (self.credit as usize).min(remaining).min(OUTPUT_CHUNK);
        if count < remaining.min(1024) {
            return Ok(());
        }
        let written = terminal
            .output
            .write(&self.bytes[self.offset..self.offset + count])?;
        self.offset += written;
        self.credit -= written as f64;
        Ok(())
    }

    pub fn draw(
        &mut self,
        terminal: &mut Terminal,
        frame: &Frame,
        colors: &Colors,
        now: Instant,
    ) -> io::Result<usize> {
        self.bytes.clear();
        if self.recover {
            self.bytes.push(0x18);
            if self.sync {
                append_ansi(&mut self.bytes, EndSynchronizedUpdate);
            }
            terminal.sent_mouse = None;
            self.recover = false;
        }
        terminal.encode_mouse(&mut self.bytes);
        self.encode(frame, colors);
        self.offset = 0;
        let bytes = self.bytes.len();
        if bytes > 0 {
            let cost = Duration::from_nanos(bytes as u64 * 1_000_000_000 / self.bytes_per_second);
            self.next_output = now + cost;
        }
        self.pump(terminal, now)?;
        Ok(bytes)
    }

    fn encode(&mut self, frame: &Frame, colors: &Colors) {
        let control_len = self.bytes.len();
        if self.sync {
            append_ansi(&mut self.bytes, BeginSynchronizedUpdate);
        }
        let start = self.bytes.len();
        let invalidate = self.invalid;
        if invalidate {
            self.last_ink = INK;
            self.bytes.extend_from_slice(&colors.background);
            append_ansi(&mut self.bytes, Clear(ClearType::All));
        }
        let mut dirty = [false; MAX_COLUMNS];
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
            for (x, (cell, old)) in next.iter().zip(prev).enumerate() {
                dirty[x] = if invalidate {
                    *cell != BLANK
                } else {
                    cell.glyph != old.glyph
                        || (cell.ink != old.ink && colors.key(cell.ink) != colors.key(old.ink))
                };
                if dirty[x] {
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
                append_ansi(
                    &mut self.bytes,
                    MoveTo(self.origin.0 + x as u16, self.origin.1 + y as u16),
                );
                loop {
                    let cell = next[x];
                    if cell.ink != INK {
                        let color = colors.key(cell.ink);
                        if color != self.last_ink {
                            self.bytes.extend_from_slice(colors.foreground(color));
                            self.last_ink = color;
                        }
                    }
                    if cell.glyph.is_ascii() {
                        self.bytes.push(cell.glyph as u8);
                    } else {
                        self.bytes
                            .extend_from_slice(cell.glyph.encode_utf8(&mut [0; 4]).as_bytes());
                    }
                    x += 1;
                    if x == end {
                        break;
                    }
                    if !bulk && !dirty[x..(x + 3).min(end)].contains(&true) {
                        // A short, unchanged gap is cheaper than another cursor move.
                        x += dirty[x..end]
                            .iter()
                            .position(|&changed| changed)
                            .unwrap_or(end - x);
                        break;
                    }
                }
            }
        }
        if self.sync {
            if self.bytes.len() == start {
                self.bytes.truncate(control_len);
            } else {
                append_ansi(&mut self.bytes, EndSynchronizedUpdate);
            }
        }
        self.previous.copy_from(frame);
        self.invalid = false;
    }
}

fn output_budget(w: u16, h: u16) -> u64 {
    // Big terminal grids cost more for the emulator to repaint, even at the same byte rate.
    let cells = u64::from(w) * u64::from(h);
    if cells >= 8_000 { 60 * 1024 } else { 96 * 1024 }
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
        assert_eq!(frame.cells.len(), MAX_COLUMNS);
        assert!(frame.cells.iter().all(|cell| *cell == BLANK));
    }

    #[test]
    fn renderer_writes_changes_and_erases_removed_cells() {
        use crate::{config::Palette, theme::ColorMode};
        let colors = Colors::new(Palette::Acid, ColorMode::Basic);
        let mut renderer = Renderer::new(20, 5);
        renderer.sync = false;
        let mut frame = Frame::new(20, 5);
        frame.put(0, 0, 'a', shade(0, 0.00));
        renderer.encode(&frame, &colors);
        assert!(renderer.bytes.ends_with(b"a"));
        frame.put(0, 0, 'a', shade(0, 0.10));
        renderer.bytes.clear();
        renderer.encode(&frame, &colors);
        assert!(renderer.bytes.is_empty());
        frame.clear();
        renderer.encode(&frame, &colors);
        assert_eq!(renderer.bytes, b"\x1b[1;1H ");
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
