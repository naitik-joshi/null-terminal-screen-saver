use std::{
    env, fmt, io, panic,
    time::{Duration, Instant},
};

use crossterm::{
    Command,
    cursor::{Hide, MoveRight, MoveTo, Show},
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
    paper: u8,
}

const BLANK: Cell = Cell {
    glyph: ' ',
    ink: INK,
    paper: INK,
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
    pub fn marked(&self, x: i32, y: i32) -> bool {
        self.cells[(y * self.w + x) as usize] != BLANK
    }

    #[cfg(test)]
    pub fn occupied(&self) -> usize {
        self.cells.iter().filter(|cell| **cell != BLANK).count()
    }

    #[cfg(test)]
    pub fn same_cells(&self, other: &Self) -> bool {
        self.cells == other.cells
    }

    pub fn clear(&mut self) {
        self.cells.fill(BLANK);
    }

    pub fn put(&mut self, x: i32, y: i32, glyph: char, ink: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.cells[(y * self.w + x) as usize] = if glyph == ' ' || ink == INK {
                BLANK
            } else {
                Cell {
                    glyph,
                    ink,
                    paper: INK,
                }
            };
        }
    }

    pub fn halves(&mut self, x: i32, y: i32, upper: u8, lower: u8) {
        let cell = half_cell(upper, lower);
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.cells[(y * self.w + x) as usize] = cell;
        }
    }

    /// Paint one vertical half-pixel, preserving a previously painted opposite half.
    pub fn half(&mut self, x: i32, sub_y: i32, ink: u8) {
        if x < 0 || x >= self.w || sub_y < 0 || sub_y >= self.h * 2 {
            return;
        }
        let cell = &mut self.cells[((sub_y / 2) * self.w + x) as usize];
        let (upper, lower) = match cell.glyph {
            '█' => (cell.ink, cell.ink),
            '▀' => (cell.ink, cell.paper),
            '▄' => (cell.paper, cell.ink),
            _ => (INK, INK),
        };
        *cell = if sub_y % 2 == 0 {
            half_cell(ink, lower)
        } else {
            half_cell(upper, ink)
        };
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
                let opacity = if reveal < 0.0 {
                    *cell = *old;
                    1.0 - progress * 0.7
                } else {
                    (reveal / 0.22).min(1.0)
                };
                cell.ink = fade(cell.ink, opacity);
                if cell.paper != INK {
                    *cell = half_cell(cell.ink, fade(cell.paper, opacity));
                } else if cell.ink == INK {
                    *cell = BLANK;
                }
            }
        }
    }
}

fn half_cell(upper: u8, lower: u8) -> Cell {
    match (upper, lower) {
        (INK, INK) => BLANK,
        (INK, lower) => Cell {
            glyph: '▄',
            ink: lower,
            paper: INK,
        },
        (upper, INK) => Cell {
            glyph: '▀',
            ink: upper,
            paper: INK,
        },
        (upper, lower) if upper == lower => Cell {
            glyph: '█',
            ink: upper,
            paper: INK,
        },
        (upper, lower) => Cell {
            glyph: '▀',
            ink: upper,
            paper: lower,
        },
    }
}

#[cfg(unix)]
pub fn input_closed() -> bool {
    let mut tty = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: 0,
        revents: 0,
    };
    // End a disconnected session even when the terminal sent no SIGHUP.
    (unsafe { libc::poll(&mut tty, 1, 0) > 0 })
        && tty.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0
}

#[cfg(unix)]
struct InputMode {
    flags: libc::c_int,
    original: libc::termios,
}

#[cfg(unix)]
impl InputMode {
    fn enable() -> io::Result<Self> {
        let fd = libc::STDIN_FILENO;
        let mut original = std::mem::MaybeUninit::<libc::termios>::uninit();
        if unsafe { libc::tcgetattr(fd, original.as_mut_ptr()) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        // A split event must not block Crossterm's follow-up read.
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            flags,
            original: unsafe { original.assume_init() },
        })
    }

    fn restore(&self) {
        // Drop any queued mouse input without waiting for tty output to drain.
        let fd = libc::STDIN_FILENO;
        unsafe {
            libc::tcflush(fd, libc::TCIFLUSH);
            libc::tcsetattr(fd, libc::TCSANOW, &self.original);
        }
    }
}

#[cfg(unix)]
impl Drop for InputMode {
    fn drop(&mut self) {
        unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_SETFL, self.flags) };
    }
}

pub struct Terminal {
    output: Output,
    #[cfg(unix)]
    _input_mode: InputMode,
    wanted_mouse: bool,
    used_mouse: bool,
    sent_mouse: Option<bool>,
    paste: bool,
    #[cfg(windows)]
    _output_mode: OutputMode,
}

impl Terminal {
    pub fn enter() -> io::Result<Self> {
        #[cfg(windows)]
        let output_mode = OutputMode::enable()?;
        // Open output after input so their flag guards unwind in reverse
        // order if the descriptors share the shell's open file description.
        #[cfg(unix)]
        let input_mode = InputMode::enable()?;
        let output = Output::open()?;
        terminal::enable_raw_mode()?;
        let session = Self {
            output,
            #[cfg(unix)]
            _input_mode: input_mode,
            wanted_mouse: false,
            used_mouse: false,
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
                self.used_mouse = true;
            } else {
                append_ansi(bytes, DisableMouseCapture);
            }
            self.sent_mouse = Some(self.wanted_mouse);
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // CAN discards an escape sequence that may have been cut short by an aborted frame.
        let mut restore = vec![0x18];
        if sync_supported() {
            append_ansi(&mut restore, EndSynchronizedUpdate);
        }
        if self.used_mouse {
            append_ansi(&mut restore, DisableMouseCapture);
        }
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
        let _ = terminal::disable_raw_mode();
        #[cfg(unix)]
        self._input_mode.restore();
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

pub(crate) const MAX_COLUMNS: usize = 400;
const MAX_ROWS: u16 = 144;
const OUTPUT_CHUNK: usize = 32 * 1024;
const OUTPUT_BURST: f64 = 48.0 * 1024.0;
const RETRY: Duration = Duration::from_millis(8);

pub fn viewport_origin(w: u16, h: u16) -> (u16, u16) {
    (
        w.saturating_sub(MAX_COLUMNS as u16) / 2,
        h.saturating_sub(MAX_ROWS) / 2,
    )
}

#[derive(Clone, Copy, Default)]
pub struct Transport {
    pub bytes: u64,
    pub completed: u64,
    pub slices: u64,
    pub stalls: u64,
    pub writes: u64,
    pub last_complete: Option<Instant>,
}

pub struct Renderer {
    previous: Frame,
    bytes: Vec<u8>,
    invalid: bool,
    sync: bool,
    last_color: (u8, u8),
    offset: usize,
    origin: (u16, u16),
    ceiling: u64,
    rate: u64,
    credit: f64,
    credit_at: Instant,
    write_due: Instant,
    blocked: u8,
    painting: bool,
    pub stats: Transport,
}

impl Renderer {
    pub fn new(w: u16, h: u16) -> Self {
        Self {
            previous: Frame::new(w, h),
            bytes: Vec::with_capacity(32 * 1024),
            invalid: true,
            sync: sync_supported(),
            last_color: (INK, INK),
            offset: 0,
            origin: viewport_origin(w, h),
            ceiling: output_budget(w, h),
            rate: output_budget(w, h) / 2,
            credit: OUTPUT_BURST,
            credit_at: Instant::now(),
            write_due: Instant::now(),
            blocked: 0,
            painting: false,
            stats: Transport::default(),
        }
    }

    pub fn resize(&mut self, w: u16, h: u16) {
        self.previous.resize(w, h);
        self.origin = viewport_origin(w, h);
        self.ceiling = output_budget(w, h);
        self.rate = self.rate.min(self.ceiling);
        self.invalid = true;
    }

    pub fn invalidate(&mut self) {
        self.invalid = true;
    }

    pub fn ready(&mut self, terminal: &Terminal, now: Instant) -> io::Result<bool> {
        self.pump(terminal, now)?;
        Ok(self.offset == self.bytes.len())
    }

    pub fn deadline(&self, draw: Instant) -> Instant {
        if self.offset < self.bytes.len() {
            draw.min(self.write_due)
        } else {
            draw
        }
    }

    fn pump(&mut self, terminal: &Terminal, now: Instant) -> io::Result<()> {
        let remaining = self.bytes.len() - self.offset;
        if remaining == 0 || now < self.write_due {
            return Ok(());
        }
        let refill = now.saturating_duration_since(self.credit_at).as_secs_f64();
        self.credit = (self.credit + refill * self.rate as f64).min(OUTPUT_BURST);
        self.credit_at = now;
        let count = (self.credit as usize).min(remaining).min(OUTPUT_CHUNK);
        let useful = remaining.min(768);
        if count < useful {
            self.write_due = now
                + Duration::from_secs_f64((useful as f64 - self.credit) / self.rate as f64)
                    .max(Duration::from_millis(2));
            return Ok(());
        }
        let end = self.offset + count;
        #[cfg(windows)]
        let end = {
            let mut end = end;
            while end < self.bytes.len() && self.bytes[end] & 0xc0 == 0x80 {
                end -= 1;
            }
            end
        };
        self.stats.writes += 1;
        let written = terminal.output.write(&self.bytes[self.offset..end])?;
        self.offset += written;
        self.credit -= written as f64;
        self.stats.bytes += written as u64;
        if self.painting && self.offset == self.bytes.len() {
            self.stats.completed += 1;
            self.stats.last_complete = Some(Instant::now());
        }
        if written == 0 {
            self.stats.stalls += 1;
            self.blocked = self.blocked.saturating_add(1);
            if self.blocked >= 5 {
                self.rate = (self.rate * 3 / 4).max(self.ceiling / 4);
            }
            self.write_due = now
                + if self.blocked < 5 {
                    Duration::from_millis(1)
                } else {
                    RETRY
                };
        } else {
            self.blocked = 0;
            self.rate = (self.rate + written as u64 / 2).min(self.ceiling);
            self.write_due = now + Duration::from_micros(350);
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        terminal: &mut Terminal,
        frame: &Frame,
        colors: &Colors,
        now: Instant,
    ) -> io::Result<usize> {
        debug_assert_eq!(self.offset, self.bytes.len());
        self.bytes.clear();
        terminal.encode_mouse(&mut self.bytes);
        let controls = self.bytes.len();
        self.encode(frame, colors);
        let bytes = self.bytes.len() - controls;
        self.painting = bytes > 0;
        self.offset = 0;
        self.write_due = now;
        self.pump(terminal, now)?;
        Ok(bytes)
    }

    fn encode(&mut self, frame: &Frame, colors: &Colors) {
        let control_len = self.bytes.len();
        if self.sync {
            append_ansi(&mut self.bytes, BeginSynchronizedUpdate);
        }
        let start = self.bytes.len();
        if self.invalid {
            self.last_color = (INK, INK);
            self.bytes.extend_from_slice(&colors.background);
            append_ansi(&mut self.bytes, Clear(ClearType::All));
            self.previous.clear();
            self.invalid = false;
        }
        let mut dirty = [false; MAX_COLUMNS];
        let w = frame.w as usize;
        let h = frame.h as usize;
        for y in 0..h {
            let range = y * w..(y + 1) * w;
            let next = &frame.cells[range.clone()];
            let prev = &self.previous.cells[range.clone()];
            if next == prev {
                continue;
            }
            let mut first = w;
            let mut end = 0;
            for (x, (cell, old)) in next.iter().zip(prev).enumerate() {
                dirty[x] = cell != old && visible_cell(*cell, colors) != visible_cell(*old, colors);
                if dirty[x] {
                    first = first.min(x);
                    end = x + 1;
                }
            }
            if end == 0 {
                continue;
            }
            let trailing = if end - first > 5 {
                next.iter()
                    .rposition(|cell| *cell != BLANK)
                    .map_or(0, |x| x + 1)
            } else {
                w
            };
            let mut x = first;
            let mut cursor = None;
            let row = self.origin.1 + y as u16;
            while x < end {
                let absolute = self.origin.0 + x as u16;
                let absolute_cost = 4 + digits(absolute as usize + 1) + digits(row as usize + 1);
                if let Some(col) = cursor
                    && move_cost(x - col) < absolute_cost
                {
                    if x == col + 1 {
                        self.bytes.extend_from_slice(b"\x1b[C");
                    } else {
                        append_ansi(&mut self.bytes, MoveRight((x - col) as u16));
                    }
                } else {
                    append_ansi(&mut self.bytes, MoveTo(absolute, row));
                }
                while x < end {
                    if x >= trailing && end - x > 5 {
                        if self.last_color.1 != INK {
                            self.bytes.extend_from_slice(&colors.background);
                            self.last_color.1 = INK;
                        }
                        append_ansi(&mut self.bytes, Clear(ClearType::UntilNewLine));
                        x = end;
                        break;
                    }
                    push_cell(&mut self.bytes, &mut self.last_color, next[x], colors);
                    x += 1;
                    let gap = dirty[x..end]
                        .iter()
                        .position(|&different| different)
                        .unwrap_or(end - x);
                    if gap == 0 {
                        continue;
                    }
                    let next_change = x + gap;
                    if next_change == end || !bridge(&next[x..next_change], self.last_color, colors)
                    {
                        cursor = Some(x);
                        x = next_change;
                        break;
                    }
                    for &cell in &next[x..next_change] {
                        push_cell(&mut self.bytes, &mut self.last_color, cell, colors);
                    }
                    x = next_change;
                }
            }
        }
        self.previous.copy_from(frame);
        if self.sync {
            if self.bytes.len() == start {
                self.bytes.truncate(control_len);
            } else {
                append_ansi(&mut self.bytes, EndSynchronizedUpdate);
            }
        }
    }
}

fn digits(value: usize) -> usize {
    if value < 10 {
        1
    } else if value < 100 {
        2
    } else {
        3
    }
}

fn move_cost(gap: usize) -> usize {
    3 + digits(gap)
}

fn bridge(cells: &[Cell], mut state: (u8, u8), colors: &Colors) -> bool {
    let limit = move_cost(cells.len());
    let mut cost = 0;
    for &cell in cells {
        let (glyph, next) = rendition(cell, state, colors);
        cost += glyph.len_utf8() + color_cost(colors, state, next);
        if cost >= limit {
            return false;
        }
        state = next;
    }
    true
}

fn color_cost(colors: &Colors, state: (u8, u8), next: (u8, u8)) -> usize {
    let foreground = next.0 != state.0;
    let background = next.1 != state.1;
    let fg = if foreground {
        colors.foreground(next.0).len()
    } else {
        0
    };
    let bg = if background {
        colors.paper(next.1).len()
    } else {
        0
    };
    fg + bg - usize::from(fg > 0 && bg > 0) * 2
}

// Indexed palettes can collapse two distinct half-cell tones to one swatch.
// Compare the resulting pixels before spending a cursor move or a glyph.
fn visible_cell(cell: Cell, colors: &Colors) -> Cell {
    let ink = colors.key(cell.ink);
    let paper = colors.key(cell.paper);
    if cell.glyph == '▀' && ink != INK && ink == paper {
        half_cell(ink, ink)
    } else {
        Cell {
            glyph: cell.glyph,
            ink,
            paper,
        }
    }
}

fn rendition(cell: Cell, state: (u8, u8), colors: &Colors) -> (char, (u8, u8)) {
    let cell = visible_cell(cell, colors);
    let foreground = if cell.ink == INK { state.0 } else { cell.ink };
    let normal = (foreground, cell.paper);
    match cell.glyph {
        '▀' if normal.0 != INK && normal.1 != INK => {
            let swapped = (normal.1, normal.0);
            if color_cost(colors, state, swapped) < color_cost(colors, state, normal) {
                return ('▄', swapped);
            }
        }
        '█' if normal.0 != INK => {
            // A full block covers its paper completely. Keep the active paper
            // until the next glyph that actually exposes it.
            let block = (normal.0, state.1);
            let solid = (state.0, normal.0);
            if color_cost(colors, state, solid) + 1 < color_cost(colors, state, block) + 3 {
                return (' ', solid);
            }
            return ('█', block);
        }
        _ => {}
    }
    (cell.glyph, normal)
}

fn push_cell(bytes: &mut Vec<u8>, state: &mut (u8, u8), cell: Cell, colors: &Colors) {
    let (glyph, (ink, paper)) = rendition(cell, *state, colors);
    let fg = if ink != state.0 {
        colors.foreground(ink)
    } else {
        &[]
    };
    let bg = if paper != state.1 {
        colors.paper(paper)
    } else {
        &[]
    };
    if !fg.is_empty() && !bg.is_empty() {
        bytes.extend_from_slice(&fg[..fg.len() - 1]);
        bytes.push(b';');
        bytes.extend_from_slice(&bg[2..]);
    } else {
        bytes.extend_from_slice(fg);
        bytes.extend_from_slice(bg);
    }
    *state = (ink, paper);
    let mut encoded = [0; 4];
    bytes.extend_from_slice(glyph.encode_utf8(&mut encoded).as_bytes());
}

fn output_budget(w: u16, h: u16) -> u64 {
    let cells = u64::from(w) * u64::from(h);
    // Reserve bandwidth by viewport area, and reduce it on sustained short writes.
    (cells * 130).clamp(256 * 1024, 2 * 1024 * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::shade;

    #[test]
    fn resized_renderer_preserves_a_partially_written_transaction() {
        let mut renderer = Renderer::new(80, 24);
        renderer
            .bytes
            .extend_from_slice(b"\x1b[?2026h\x1b[2;30Hbody\x1b[?2026l");
        renderer.offset = 12;
        let pending = renderer.bytes[renderer.offset..].to_vec();
        renderer.resize(144, 48);
        assert_eq!(&renderer.bytes[renderer.offset..], pending);
        assert!(renderer.invalid);
        assert_eq!(renderer.previous.w, 144);
    }

    #[test]
    fn spans_choose_relative_cursor_motion_for_longer_gaps() {
        use crate::{config::Palette, theme::ColorMode};
        let mut frame = Frame::new(35, 15);
        let ink = shade(0, 0.73);
        frame.put(1, 11, 'a', ink);
        frame.put(18, 11, 'b', ink);
        let mut renderer = Renderer::new(35, 15);
        renderer.sync = false;
        renderer.encode(
            &frame,
            &Colors::new(Palette::Amber, ColorMode::Basic, None, None),
        );
        assert!(renderer.bytes.windows(5).any(|bytes| bytes == b"\x1b[16C"));
    }

    #[test]
    fn half_pixels_compose_in_either_order() {
        let mut frame = Frame::new(1, 1);
        for (a, b) in [(0, 1), (1, 0)] {
            frame.clear();
            frame.half(0, a, 5 + a as u8);
            frame.half(0, b, 5 + b as u8);
            assert_eq!(frame.cells[0], half_cell(5, 6));
            frame.half(0, 1, 5);
            assert_eq!(frame.cells[0], half_cell(5, 5));
        }
    }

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
        let colors = Colors::new(Palette::Acid, ColorMode::Basic, None, None);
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
    fn dense_updates_encode_a_coherent_snapshot() {
        use crate::{config::Palette, theme::ColorMode};
        let colors = Colors::new(Palette::Acid, ColorMode::TrueColor, None, None);
        let mut renderer = Renderer::new(211, 49);
        renderer.sync = false;
        let mut frame = Frame::new(211, 49);
        for row in 0..frame.h {
            for col in 0..frame.w {
                frame.put(col, row, 'A', shade(0, (col % 12) as f32 / 11.0));
            }
        }
        renderer.encode(&frame, &colors);
        assert!(renderer.previous.same_cells(&frame));
        assert!(renderer.bytes.ends_with(b"A"));
        renderer.bytes.clear();
        renderer.encode(&frame, &colors);
        assert!(renderer.bytes.is_empty());
    }

    #[test]
    fn half_blocks_restore_the_canvas_background_before_writing_text() {
        use crate::{config::Palette, theme::ColorMode};
        let colors = Colors::new(Palette::Mocha, ColorMode::TrueColor, None, None);
        let upper = shade(1, 1.0);
        let lower = shade(2, 1.0);
        let mut renderer = Renderer::new(8, 2);
        renderer.sync = false;
        let mut frame = Frame::new(8, 2);
        frame.halves(0, 0, upper, lower);
        frame.put(1, 0, 'A', upper);
        renderer.encode(&frame, &colors);
        let restore = ["▀".as_bytes(), colors.background.as_slice(), b"A"].concat();
        assert!(renderer.bytes.ends_with(&restore));
        assert_eq!(renderer.last_color.1, INK);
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
