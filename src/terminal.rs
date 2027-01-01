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
    scene::hash,
    theme::{Colors, INK, Ink, VOID, flow, light_of},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub ink: Ink,
    pub paper: Ink,
}

/// Block glyphs by the quarters they fill: top left, top right, bottom left,
/// bottom right, from the lowest bit up.
const QUARTERS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

impl Cell {
    pub fn solid(ink: Ink) -> Self {
        if ink == INK {
            BLANK
        } else {
            Self {
                glyph: '█',
                ink,
                paper: INK,
            }
        }
    }

    /// The one colour a flat cell has, if it is flat.
    pub fn flat(self) -> Option<Ink> {
        match self.glyph {
            '█' => Some(self.ink),
            ' ' => Some(self.paper),
            _ => None,
        }
    }

    /// The glyph that fills exactly the quarters this one leaves empty.
    fn inverse(self) -> Option<char> {
        let mask = QUARTERS.iter().position(|&known| known == self.glyph)?;
        Some(QUARTERS[15 - mask])
    }

    /// Ink on top of whatever colour the cell already had.
    pub fn base(self) -> Ink {
        match self.glyph {
            '█' | '▀' | '▛' | '▜' | '▙' | '▟' | '▆' | '▇' | '▊' | '▌' => {
                if self.ink == VOID { INK } else { self.ink }
            }
            _ => self.paper,
        }
    }

    /// Colours of the four quarters, when the glyph is made of quarters.
    pub fn quarters(self) -> Option<[Ink; 4]> {
        let mask = match self.glyph {
            ' ' => 0,
            '█' => 15,
            '▀' => 3,
            '▄' => 12,
            glyph => QUARTERS.iter().position(|&known| known == glyph)?,
        };
        Some(std::array::from_fn(|quarter| {
            if mask >> quarter & 1 == 1 {
                self.ink
            } else {
                self.paper
            }
        }))
    }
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
    pub fn reads(&self, text: &str) -> bool {
        let glyphs: String = self.cells.iter().map(|cell| cell.glyph).collect();
        glyphs.contains(text)
    }

    #[cfg(test)]
    pub fn same_cells(&self, other: &Self) -> bool {
        self.cells == other.cells
    }

    pub fn clear(&mut self) {
        self.cells.fill(BLANK);
    }

    fn at(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        let inside = x >= 0 && y >= 0 && x < self.w && y < self.h;
        inside.then(|| &mut self.cells[(y * self.w + x) as usize])
    }

    pub fn cell(&self, x: i32, y: i32) -> Option<Cell> {
        let inside = x >= 0 && y >= 0 && x < self.w && y < self.h;
        inside.then(|| self.cells[(y * self.w + x) as usize])
    }

    /// Whether block art already covers part of this cell.
    pub fn lit(&self, x: i32, y: i32) -> bool {
        self.cell(x, y)
            .is_some_and(|cell| cell.paper != INK || QUARTERS[1..].contains(&cell.glyph))
    }

    pub fn set(&mut self, x: i32, y: i32, cell: Cell) {
        if let Some(slot) = self.at(x, y) {
            *slot = cell;
        }
    }

    pub fn put(&mut self, x: i32, y: i32, glyph: char, ink: Ink) {
        self.set(
            x,
            y,
            if glyph == ' ' || ink == INK {
                BLANK
            } else {
                Cell {
                    glyph,
                    ink,
                    paper: INK,
                }
            },
        );
    }

    /// Draw a glyph while keeping the colour that is already behind it.
    pub fn over(&mut self, x: i32, y: i32, glyph: char, ink: Ink) {
        if ink != INK
            && let Some(cell) = self.at(x, y)
        {
            *cell = Cell {
                glyph,
                ink,
                paper: cell.base(),
            };
        }
    }

    /// Add a fine dot, on a grid of two by four dots in every cell.
    pub fn dot(&mut self, sub_x: i32, sub_y: i32, ink: Ink) {
        const BITS: [u32; 8] = [0x01, 0x08, 0x02, 0x10, 0x04, 0x20, 0x40, 0x80];
        // The fonts Terminal.app uses have no Braille, and each borrowed glyph
        // costs it as much as a whole run. These three dots are always there.
        const PLAIN: [char; 8] = [' ', '˙', '·', ':', '.', ':', ':', ':'];
        if sub_x < 0 || sub_y < 0 {
            return;
        }
        if let Some(cell) = self.at(sub_x / 2, sub_y / 4) {
            let (x, y) = (sub_x % 2, sub_y % 4);
            let glyph = if braille() {
                let bit = BITS[(y * 2 + x) as usize];
                match cell.glyph {
                    glyph @ '\u{2800}'..='\u{28ff}' => char::from_u32(glyph as u32 | bit),
                    _ => char::from_u32(0x2800 | bit),
                }
                .unwrap_or('·')
            } else {
                let held = PLAIN.iter().position(|&dot| dot == cell.glyph);
                PLAIN[held.unwrap_or(0) | [1, 2, 2, 4][y as usize]]
            };
            *cell = Cell {
                glyph,
                ink,
                paper: cell.base(),
            };
        }
    }

    /// Paint a quarter of a cell, on a grid twice as fine in both directions.
    pub fn speck(&mut self, sub_x: i32, sub_y: i32, ink: Ink) {
        if sub_x < 0 || sub_y < 0 {
            return;
        }
        if let Some(cell) = self.at(sub_x / 2, sub_y / 2) {
            let quarter = 1 << (sub_x % 2 + sub_y % 2 * 2);
            // Two specks of one colour share a cell. Anything else gives way.
            let mask = cell
                .quarters()
                .filter(|inks| cell.ink == ink && cell.glyph != '█' && inks.contains(&ink))
                .map_or(quarter, |inks| {
                    (0..4)
                        .filter(|&i| inks[i] == ink)
                        .fold(quarter, |mask, i| mask | 1 << i)
                });
            let paper = if mask == quarter {
                cell.base()
            } else {
                cell.paper
            };
            *cell = if paper == ink {
                Cell::solid(ink)
            } else {
                Cell {
                    glyph: QUARTERS[mask],
                    ink,
                    paper,
                }
            };
        }
    }

    /// Four brightness samples become the best single block glyph, coloured
    /// along the scene's gradient. Twice the width of half blocks for the same
    /// number of cells.
    pub fn glow(&mut self, x: i32, y: i32, light: [f32; 4]) {
        self.mosaic(x, y, light, flow);
    }

    /// The same, with brightness mapped to colour by the caller.
    pub fn mosaic(&mut self, x: i32, y: i32, light: [f32; 4], ink: impl Fn(f32) -> Ink) {
        let (mut low, mut high) = (light[0], light[0]);
        for value in &light[1..] {
            low = low.min(*value);
            high = high.max(*value);
        }
        if high < 0.012 {
            return;
        }
        let cell = if high - low < 0.055 {
            Cell::solid(ink(light.iter().sum::<f32>() * 0.25))
        } else {
            let middle = (low + high) * 0.5;
            let (mut mask, mut lit, mut dark) = (0_usize, 0.0, 0.0);
            for (quarter, value) in light.into_iter().enumerate() {
                if value >= middle {
                    mask |= 1 << quarter;
                    lit += value;
                } else {
                    dark += value;
                }
            }
            let count = mask.count_ones() as f32;
            shape(mask, ink(lit / count), ink(dark / (4.0 - count)))
        };
        self.set(x, y, cell);
    }

    /// Copy a finished picture of the same size.
    pub fn blit(&mut self, source: &[Cell]) {
        self.cells.copy_from_slice(source);
    }

    /// Redraw block art with plain characters for terminals limited to ASCII.
    pub fn flatten(&mut self) {
        for cell in &mut self.cells {
            if cell.glyph.is_ascii() && cell.paper == INK {
                continue;
            }
            let ink = if cell.glyph == ' ' {
                cell.paper
            } else {
                cell.ink
            };
            let covered = light_of(ink).max(light_of(cell.paper));
            let glyph = match cell.glyph {
                glyph if glyph.is_ascii_graphic() => glyph,
                '│' | '┃' | '╵' => '|',
                '─' | '━' => '-',
                '·' | '•' | '\u{2800}'..='\u{28ff}' => '.',
                '╭' | '╮' | '╰' | '╯' | '✦' | '◆' | '◈' => '+',
                '╱' => '/',
                '★' => '*',
                _ => b" .,:;+=oxO#%@"[(covered * 12.0) as usize] as char,
            };
            let ink = if light_of(cell.paper) > light_of(ink) {
                cell.paper
            } else {
                ink
            };
            *cell = if glyph == ' ' || ink == INK || ink == VOID {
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

    pub fn text(&mut self, x: i32, y: i32, text: &str, width: i32, ink: Ink, ascii: bool) {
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

    /// Text laid over the picture instead of cutting a box out of it.
    pub fn caption(&mut self, x: i32, y: i32, text: &str, width: i32, ink: Ink, ascii: bool) {
        for (index, glyph) in text
            .chars()
            .filter(|ch| safe_char(*ch))
            .take(width.max(0) as usize)
            .enumerate()
        {
            let glyph = if ascii && !glyph.is_ascii() {
                '?'
            } else {
                glyph
            };
            self.over(x + index as i32, y, glyph, ink);
        }
    }

    /// Lay a sheet of text and figures over the picture. Empty cells stay clear
    /// and everything else keeps the colour behind it.
    pub fn overlay(&mut self, sheet: &Self) {
        for (cell, over) in self.cells.iter_mut().zip(&sheet.cells) {
            if *over != BLANK {
                let paper = if over.paper == INK {
                    cell.base()
                } else {
                    over.paper
                };
                *cell = Cell { paper, ..*over };
            }
        }
    }

    pub fn erase(&mut self, x: i32, y: i32, width: i32, height: i32) {
        for row in y.max(0)..(y + height).min(self.h) {
            let start = (row * self.w + x.clamp(0, self.w)) as usize;
            let end = (row * self.w + (x + width).clamp(0, self.w)) as usize;
            self.cells[start..end].fill(BLANK);
        }
    }

    /// Hide part of the picture behind a grain that opens from the middle.
    /// Nothing is visible at 0 and everything is at 1.
    pub fn dissolve(&mut self, shown: f32) {
        if shown >= 1.0 {
            return;
        }
        let (cx, cy) = (self.w as f32 * 0.5, self.h as f32 * 0.5);
        for (y, row) in self.cells.chunks_exact_mut(self.w as usize).enumerate() {
            let dy = (y as f32 + 0.5 - cy) / cy;
            for (x, cell) in row.iter_mut().enumerate() {
                let dx = (x as f32 + 0.5 - cx) / cx;
                // Grain in short horizontal flecks keeps colour runs together.
                let grain = (hash((x / 3) as u32 ^ (y as u32) << 12) & 255) as f32 / 255.0;
                if shown * 1.02 < (dx * dx + dy * dy).sqrt() * 0.48 + grain * 0.32 {
                    *cell = BLANK;
                }
            }
        }
    }
}

/// A block glyph with the masked quarters in one ink and the rest in another.
pub fn shape(mask: usize, ink: Ink, rest: Ink) -> Cell {
    match mask {
        0 => Cell::solid(rest),
        15 => Cell::solid(ink),
        _ if ink == rest => Cell::solid(ink),
        _ if ink == INK => Cell {
            glyph: QUARTERS[15 - mask],
            ink: rest,
            paper: INK,
        },
        _ => Cell {
            glyph: QUARTERS[mask],
            ink,
            paper: rest,
        },
    }
}

/// Sleeps until there is something to do: input, a signal, room in a full
/// terminal pipe, or the next deadline. Nothing here runs on a timer of its own.
#[cfg(unix)]
pub struct Waiter {
    signals: std::os::unix::net::UnixStream,
    pub quit: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(unix)]
impl Waiter {
    pub fn new() -> io::Result<Self> {
        let quit = std::sync::Arc::default();
        let (signals, notify) = std::os::unix::net::UnixStream::pair()?;
        signals.set_nonblocking(true)?;
        for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            signal_hook::flag::register(signal, std::sync::Arc::clone(&quit))?;
        }
        for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGWINCH] {
            signal_hook::low_level::pipe::register(signal, notify.try_clone()?)?;
        }
        Ok(Self { signals, quit })
    }

    /// True when there is input or a signal for the event reader.
    pub fn wait(&self, limit: Duration, blocked: Option<libc::c_int>) -> bool {
        use std::{io::Read as _, os::fd::AsRawFd};
        let signals = self.signals.as_raw_fd();
        // select takes microseconds. poll would round a frame to whole milliseconds.
        let readable = unsafe {
            let mut reading: libc::fd_set = std::mem::zeroed();
            let mut writing: libc::fd_set = std::mem::zeroed();
            libc::FD_SET(libc::STDIN_FILENO, &mut reading);
            libc::FD_SET(signals, &mut reading);
            if let Some(fd) = blocked {
                libc::FD_SET(fd, &mut writing);
            }
            let mut timeout = libc::timeval {
                tv_sec: limit.as_secs().min(3600) as _,
                tv_usec: limit.subsec_micros() as _,
            };
            let ready = libc::select(
                signals.max(blocked.unwrap_or(0)) + 1,
                &mut reading,
                &mut writing,
                std::ptr::null_mut(),
                &mut timeout,
            );
            // An interrupted wait was a signal.
            ready < 0
                || ready > 0
                    && (libc::FD_ISSET(libc::STDIN_FILENO, &reading)
                        || libc::FD_ISSET(signals, &reading))
        };
        let mut drain = [0; 64];
        while (&self.signals).read(&mut drain).is_ok_and(|n| n > 0) {}
        readable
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

    #[cfg(unix)]
    pub fn fd(&self) -> libc::c_int {
        self.output.fd()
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
    pub stalls: u64,
    pub writes: u64,
    pub last_complete: Option<Instant>,
}

pub struct Renderer {
    previous: Frame,
    bytes: Vec<u8>,
    invalid: bool,
    sync: bool,
    last_color: (Ink, Ink),
    target: Vec<Cell>,
    turn: u32,
    /// More frames are on the way, so mild changes may wait their turn.
    pub patient: bool,
    offset: usize,
    /// First and last rows the previous probe changed.
    #[cfg(test)]
    span: (usize, usize),
    origin: (u16, u16),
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
            target: Vec::with_capacity(MAX_COLUMNS),
            turn: 0,
            patient: false,
            offset: 0,
            #[cfg(test)]
            span: (0, 0),
            origin: viewport_origin(w, h),
            painting: false,
            stats: Transport::default(),
        }
    }

    pub fn resize(&mut self, w: u16, h: u16) {
        self.previous.resize(w, h);
        self.origin = viewport_origin(w, h);
        self.invalid = true;
    }

    pub fn invalidate(&mut self) {
        self.invalid = true;
    }

    /// Push out whatever is still in flight. True once the terminal has it all.
    pub fn ready(&mut self, terminal: &Terminal) -> io::Result<bool> {
        while self.offset < self.bytes.len() {
            self.stats.writes += 1;
            #[cfg(unix)]
            let end = self.bytes.len();
            #[cfg(windows)]
            let end = {
                // Consoles accept text, so never split a character.
                let mut end = (self.offset + 32 * 1024).min(self.bytes.len());
                while end < self.bytes.len() && self.bytes[end] & 0xc0 == 0x80 {
                    end -= 1;
                }
                end
            };
            let written = terminal.output.write(&self.bytes[self.offset..end])?;
            self.offset += written;
            self.stats.bytes += written as u64;
            if written == 0 {
                self.stats.stalls += 1;
                return Ok(false);
            }
            if self.painting && self.offset == self.bytes.len() {
                self.stats.completed += 1;
                self.stats.last_complete = Some(Instant::now());
            }
        }
        Ok(true)
    }

    pub fn in_flight(&self) -> bool {
        self.offset < self.bytes.len()
    }

    pub fn draw(
        &mut self,
        terminal: &mut Terminal,
        frame: &Frame,
        colors: &Colors,
    ) -> io::Result<usize> {
        debug_assert_eq!(self.offset, self.bytes.len());
        self.bytes.clear();
        terminal.encode_mouse(&mut self.bytes);
        let controls = self.bytes.len();
        self.encode(frame, colors);
        let bytes = self.bytes.len() - controls;
        self.painting = bytes > 0;
        self.offset = 0;
        self.ready(terminal)?;
        Ok(bytes)
    }

    /// Colour runs in each row on screen, to see where a scene spends them.
    #[cfg(test)]
    pub fn runs(&self) -> Vec<usize> {
        let style = |cell: &Cell| (cell.ink, cell.paper);
        let rows = self.previous.cells.chunks(self.previous.w as usize);
        rows.map(|row| row.chunk_by(|a, b| style(a) == style(b)).count())
            .collect()
    }

    /// What one frame asks of a terminal: bytes, repainted rows, and the colour
    /// runs and glyphs inside those rows.
    #[cfg(test)]
    pub fn probe(&mut self, frame: &Frame, colors: &Colors) -> [usize; 4] {
        let before = self.previous.cells.clone();
        self.sync = false;
        self.bytes.clear();
        self.encode(frame, colors);
        self.offset = self.bytes.len();
        let w = frame.w as usize;
        let changed =
            |y: &usize| self.previous.cells[y * w..(y + 1) * w] != before[y * w..(y + 1) * w];
        let rows = 0..frame.h as usize;
        let Some(first) = rows.clone().find(changed) else {
            return [0; 4];
        };
        let last = rows.rev().find(changed).unwrap_or(first);
        // Terminal.app repaints every row from the first change to the last, and
        // its buffers take in the changes of the frame before as well.
        let span = first.min(self.span.0)..last.max(self.span.1) + 1;
        self.span = (first, last);
        let (mut runs, mut glyphs) = (0, 0);
        for row in self.previous.cells[span.start * w..span.end * w].chunks(w) {
            // What is really sent: a lone full block travels as a coloured space.
            let mut state = (INK, INK);
            let sent: Vec<_> = row
                .iter()
                .map(|&cell| {
                    let (glyph, style) = rendition(cell, state, colors);
                    state = style;
                    (glyph, style)
                })
                .collect();
            runs += sent.chunk_by(|a, b| a.1 == b.1).count();
            glyphs += sent.iter().filter(|(glyph, _)| *glyph != ' ').count();
            // Glyphs from a fallback font each break the line they are in.
            runs += row
                .chunk_by(|a, b| is_fallback(a.glyph) == is_fallback(b.glyph))
                .filter(|run| is_fallback(run[0].glyph))
                .count();
        }
        [self.bytes.len(), span.len(), runs, glyphs]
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
        let mut target = std::mem::take(&mut self.target);
        self.turn = self.turn.wrapping_add(1);
        // Anything with contrast, such as a moving edge, goes out at once. Mild
        // changes travel together in every other frame: terminals repaint all
        // rows from the first change to the last, so scattering them costs more.
        let their_turn = !self.patient || self.turn.is_multiple_of(2);
        for y in 0..h {
            let range = y * w..(y + 1) * w;
            let wanted = &frame.cells[range.clone()];
            let prev = &mut self.previous.cells[range];
            // `previous` holds what is really on screen, so small differences
            // that were left alone can never add up.
            if wanted == prev {
                continue;
            }
            let due = wanted.iter().zip(&*prev).any(|(&cell, &old)| {
                cell != old
                    && if their_turn {
                        !similar(cell, old, |a, b| colors.alike(a, b))
                    } else {
                        !similar(cell, old, |a, b| colors.faint(a, b))
                    }
            });
            if !due {
                continue;
            }
            settle(wanted, prev, colors, &mut target);
            if colors.painted() {
                weave(&mut target, colors.key(VOID));
            }
            let next = target.as_slice();
            let mut first = w;
            let mut end = 0;
            for (x, (cell, old)) in next.iter().zip(&*prev).enumerate() {
                dirty[x] = cell != old;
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
                    .rposition(|cell| cell.glyph != ' ' || cell.paper != INK)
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
            prev.copy_from_slice(next);
        }
        self.target = target;
        if self.sync {
            if self.bytes.len() == start {
                self.bytes.truncate(control_len);
            } else {
                append_ansi(&mut self.bytes, EndSynchronizedUpdate);
            }
        }
    }
}

fn braille() -> bool {
    static BRAILLE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        env::var("TERM_PROGRAM").is_ok_and(|program| program != "Apple_Terminal")
    });
    // Tests draw what Terminal.app would get, wherever they run.
    !cfg!(test) && *BRAILLE
}

/// Glyphs the usual macOS terminal fonts have to borrow from another font.
#[cfg(test)]
fn is_fallback(glyph: char) -> bool {
    matches!(glyph, '\u{2800}'..='\u{28ff}' | '✦' | '◈' | '★' | '◆' | '╎')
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

fn bridge(cells: &[Cell], mut state: (Ink, Ink), colors: &Colors) -> bool {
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

fn color_cost(colors: &Colors, state: (Ink, Ink), next: (Ink, Ink)) -> usize {
    let fg = if next.0 != state.0 {
        colors.foreground(next.0).len()
    } else {
        0
    };
    let bg = if next.1 != state.1 {
        colors.paper(next.1).len()
    } else {
        0
    };
    fg + bg - usize::from(fg > 0 && bg > 0) * 2
}

/// Resolve a cell to the slots that own its colours. Limited palettes can turn
/// both halves into one colour.
fn visible_cell(cell: Cell, colors: &Colors) -> Cell {
    let ink = colors.key(cell.ink);
    let paper = colors.key(cell.paper);
    if ink != INK && ink == paper && cell.quarters().is_some() {
        Cell::solid(ink)
    } else {
        Cell {
            glyph: cell.glyph,
            ink,
            paper,
        }
    }
}

/// Compare what two cells look like, whichever glyphs they are built from.
fn similar(cell: Cell, old: Cell, same: impl Fn(Ink, Ink) -> bool) -> bool {
    match (cell.quarters(), old.quarters()) {
        (Some(a), Some(b)) => a.into_iter().zip(b).all(|(a, b)| same(a, b)),
        _ => cell.glyph == old.glyph && same(cell.paper, old.paper) && same(cell.ink, old.ink),
    }
}

/// Choose what a changed row should show. A cell takes the colour of its left
/// neighbour, or keeps the one it has, whenever nobody would see it.
fn settle(wanted: &[Cell], shown: &[Cell], colors: &Colors, target: &mut Vec<Cell>) {
    target.clear();
    let mut left = BLANK;
    for (&cell, &old) in wanted.iter().zip(shown) {
        let (ink, paper) = match (cell.flat(), old.flat()) {
            (Some(_), Some(held)) => (held, held),
            (None, _) if cell.glyph == old.glyph => (old.ink, old.paper),
            (None, _) if Some(cell.glyph) == old.inverse() => (old.paper, old.ink),
            _ => (INK, INK),
        };
        let borrow = |ink: Ink, held: Ink| {
            if ink == INK {
                return INK;
            }
            [left.ink, left.paper]
                .into_iter()
                .find(|&near| near != INK && near != VOID && colors.alike(ink, near))
                .unwrap_or(if held != INK && held != VOID && colors.alike(ink, held) {
                    held
                } else {
                    ink
                })
        };
        let cell = visible_cell(
            Cell {
                glyph: cell.glyph,
                ink: borrow(cell.ink, ink),
                paper: borrow(cell.paper, paper),
            },
            colors,
        );
        if cell != BLANK {
            left = cell;
        }
        target.push(cell);
    }
}

/// Terminals pay for every change of style along a row, and a style holds two
/// colours. So split the row into the longest strips that need only two and
/// write each strip in one style: spaces show one colour, full blocks the
/// other, and the glyphs between them show both. Folds in cloth, lit windows or
/// a starry row all become single runs without changing what anyone sees. `void`
/// is the slot whose code paints the backdrop's colour as a foreground.
fn weave(row: &mut [Cell], void: Ink) {
    let plain = |ink: Ink| if ink == VOID || ink == void { INK } else { ink };
    // A glyph in the colour of its own paper is as flat as a space.
    let flat_of = |cell: Cell| {
        let unseen = plain(cell.ink) == plain(cell.paper);
        cell.flat().or(unseen.then_some(cell.paper)).map(plain)
    };
    let used = row.iter().rposition(|cell| *cell != BLANK);
    let row = &mut row[..used.map_or(0, |last| last + 1)];
    let mut start = 0;
    let mut carried = INK;
    while start < row.len() {
        let mut pair = [None; 2];
        let mut fixed: Option<(Ink, Ink)> = None;
        let mut flats = [0; 2];
        let mut end = start;
        while let Some(&cell) = row.get(end) {
            let flat = flat_of(cell);
            let (a, b) = flat.map_or((plain(cell.ink), plain(cell.paper)), |ink| (ink, ink));
            let mut next = pair;
            let fits = [a, b].into_iter().all(|ink| {
                if next.contains(&Some(ink)) {
                    return true;
                }
                let free = next.iter().position(Option::is_none);
                free.map(|slot| next[slot] = Some(ink)).is_some()
            });
            let bound = flat.is_none() && cell.inverse().is_none();
            if !fits || bound && fixed.is_some_and(|style| style != (a, b)) {
                break;
            }
            pair = next;
            if bound {
                fixed = Some((a, b));
            }
            if let Some(ink) = flat {
                flats[usize::from(pair[0] != Some(ink))] += 1;
            }
            end += 1;
        }
        let (ink, paper) = match (fixed, pair) {
            (Some(style), _) => style,
            (None, [Some(only), None]) => (carried, only),
            // Spaces are the safer way to fill a cell, so most cells get them.
            (None, [Some(a), Some(b)]) if flats[0] > flats[1] => (b, a),
            (None, [Some(a), Some(b)]) => (a, b),
            _ => (INK, INK),
        };
        let single = pair[1].is_none();
        // The backdrop can be a foreground too, under its own name.
        let front = if ink == INK && !single { void } else { ink };
        for cell in &mut row[start..end] {
            let glyph = match flat_of(*cell) {
                Some(flat) if flat == paper => ' ',
                Some(_) => '█',
                None if plain(cell.ink) == ink => cell.glyph,
                None => cell.inverse().unwrap_or(cell.glyph),
            };
            *cell = if single && paper == INK {
                BLANK
            } else {
                Cell {
                    glyph,
                    ink: front,
                    paper,
                }
            };
        }
        carried = front;
        start = end.max(start + 1);
    }
}

fn rendition(cell: Cell, state: (Ink, Ink), colors: &Colors) -> (char, (Ink, Ink)) {
    let foreground = if cell.ink == INK { state.0 } else { cell.ink };
    // A full block alone on the backdrop is cheapest as a coloured space.
    if cell.glyph == '█' && cell.paper == INK && !colors.paper(cell.ink).is_empty() {
        return (' ', (state.0, cell.ink));
    }
    (cell.glyph, (foreground, cell.paper))
}

fn push_cell(bytes: &mut Vec<u8>, state: &mut (Ink, Ink), cell: Cell, colors: &Colors) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Mode, Palette},
        theme::{ColorMode, scheme, shade},
    };

    fn palette(theme: Palette, mode: ColorMode) -> Colors {
        Colors::new(&scheme(theme, Mode::Rain, None), mode)
    }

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
        let mut frame = Frame::new(35, 15);
        let ink = shade(0, 0.73);
        frame.put(1, 11, 'a', ink);
        frame.put(18, 11, 'b', ink);
        let mut renderer = Renderer::new(35, 15);
        renderer.sync = false;
        let colors = palette(Palette::Amber, ColorMode::Basic);
        // The first draw joins both letters into one run, spaces included.
        renderer.encode(&frame, &colors);
        assert!(
            renderer
                .bytes
                .windows(18)
                .any(|bytes| bytes == b"a                b")
        );
        // After that only the letters change, and the cursor skips the gap.
        frame.put(1, 11, 'c', ink);
        frame.put(18, 11, 'd', ink);
        renderer.bytes.clear();
        renderer.encode(&frame, &colors);
        assert!(renderer.bytes.windows(5).any(|bytes| bytes == b"\x1b[16C"));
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
        let colors = palette(Palette::Acid, ColorMode::Basic);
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
        let colors = palette(Palette::Acid, ColorMode::TrueColor);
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
        let colors = palette(Palette::Mocha, ColorMode::TrueColor);
        let upper = shade(1, 1.0);
        let lower = shade(2, 1.0);
        let mut renderer = Renderer::new(8, 2);
        renderer.sync = false;
        let mut frame = Frame::new(8, 2);
        frame.set(0, 0, shape(3, upper, lower));
        frame.put(1, 0, 'A', upper);
        renderer.encode(&frame, &colors);
        let restore = ["▀".as_bytes(), colors.background.as_slice(), b"A"].concat();
        assert!(renderer.bytes.ends_with(&restore));
        assert_eq!(renderer.last_color.1, INK);
    }

    type Rgb = (u8, u8, u8);

    /// Just enough of a terminal to read back what the renderer writes.
    struct Glass {
        w: usize,
        cells: Vec<(char, Rgb, Rgb)>,
        at: usize,
        style: (Rgb, Rgb),
    }

    impl Glass {
        fn new(w: usize, h: usize) -> Self {
            let unset = (255, 0, 255);
            Self {
                w,
                cells: vec![(' ', unset, unset); w * h],
                at: 0,
                style: (unset, unset),
            }
        }

        fn read(&mut self, bytes: &[u8]) {
            let text = std::str::from_utf8(bytes).unwrap();
            let mut rest = text.chars();
            while let Some(ch) = rest.next() {
                if ch != '\x1b' {
                    self.cells[self.at] = (ch, self.style.0, self.style.1);
                    self.at += 1;
                    continue;
                }
                assert_eq!(rest.next(), Some('['));
                let code: String = rest
                    .by_ref()
                    .take_while(|c| !c.is_ascii_alphabetic())
                    .collect();
                // take_while eats the final letter, so find it in the original.
                let end = text.len() - rest.as_str().len();
                let numbers: Vec<usize> = code.split(';').filter_map(|n| n.parse().ok()).collect();
                let count = numbers.first().copied().unwrap_or(1);
                match text.as_bytes()[end - 1] {
                    b'H' => self.at = (numbers[0] - 1) * self.w + numbers[1] - 1,
                    b'C' => self.at += count,
                    b'J' => self.cells.fill((' ', self.style.0, self.style.1)),
                    b'K' => {
                        let line = (self.at / self.w + 1) * self.w;
                        self.cells[self.at..line].fill((' ', self.style.0, self.style.1));
                    }
                    b'm' => {
                        let mut parts = numbers.as_slice();
                        while let [plane, tail @ ..] = parts {
                            // Three channels, a place in the table of 256, or
                            // one of the sixteen named colours.
                            let (used, color) = match (plane, tail) {
                                (38 | 48, [2, r, g, b, ..]) => (4, (*r as u8, *g as u8, *b as u8)),
                                (38 | 48, [5, place, ..]) => (2, (*place as u8, 0, 0)),
                                (30..=37 | 40..=47, _) => (0, ((plane % 10) as u8, 0, 0)),
                                (90..=97 | 100..=107, _) => (0, ((plane % 10) as u8 + 8, 0, 0)),
                                _ => panic!("unexpected style {code}"),
                            };
                            if matches!(plane, 30..=38 | 90..=97) {
                                self.style.0 = color;
                            } else {
                                self.style.1 = color;
                            }
                            parts = &tail[used..];
                        }
                    }
                    other => panic!("unexpected sequence {}", other as char),
                }
            }
        }
    }

    #[test]
    fn the_bytes_of_every_scene_draw_what_the_renderer_believes() {
        use crate::{
            audio::simulated_signal,
            config::{Config, Mode, Record, World, step},
            identity::Typography,
            information::Information,
            scene::{Look, SceneFrame, Scenes},
        };
        use clap::ValueEnum;
        let mut stages: Vec<Config> = (0..8)
            .map(|i| Config {
                scene: step(Mode::Identity, i),
                ..Config::default()
            })
            .collect();
        stages.extend(Record::value_variants().iter().map(|&record| Config {
            scene: Mode::Records,
            record,
            ..Config::default()
        }));
        stages.extend(World::value_variants().iter().map(|&world| Config {
            scene: Mode::Worlds,
            world,
            ..Config::default()
        }));
        let modes = [ColorMode::TrueColor, ColorMode::Indexed, ColorMode::Basic];
        for (config, mode) in stages.iter().flat_map(|c| modes.map(|mode| (c, mode))) {
            let (w, h) = (116_u16, 31_u16);
            let colors = Colors::new(&Look::of(config).scheme(), mode);
            // The colour a slot is sent as, read back the same way.
            let shade = |ink: Ink| {
                let mut glass = Glass::new(1, 1);
                glass.read(match ink {
                    INK => &colors.background,
                    ink => colors.paper(colors.key(ink)),
                });
                glass.style.1
            };
            let sent: Vec<_> = (0..=VOID).map(shade).collect();
            let shade = |ink: Ink| sent[usize::from(ink)];
            let mut renderer = Renderer::new(w, h);
            renderer.sync = false;
            renderer.patient = true;
            let mut glass = Glass::new(w.into(), h.into());
            let mut frame = Frame::new(w, h);
            let (mut scenes, mut title) = (Scenes::new(41), Typography::default());
            let start = std::time::Instant::now();
            let mut info = Information::new(start, None);
            info.update(start, config, false);
            for tick in 0..50 {
                let time = tick as f32 / 20.0;
                let context = SceneFrame {
                    dt: 0.05,
                    time,
                    config,
                    audio: simulated_signal(time, 0.7),
                    mouse: (tick > 20).then_some((30 + tick, 14)),
                    click: (tick == 30).then_some((70, 12)),
                };
                frame.clear();
                scenes.draw(&mut frame, &context);
                // The picture opens out of a grain, as it does on screen.
                frame.dissolve(time);
                title.draw(&mut frame, &context);
                info.draw(&mut frame, config, start);
                renderer.bytes.clear();
                renderer.encode(&frame, &colors);
                glass.read(&renderer.bytes);
                for (i, (cell, &(glyph, ink, paper))) in
                    renderer.previous.cells.iter().zip(&glass.cells).enumerate()
                {
                    let seen = Cell {
                        glyph,
                        ink: 1,
                        paper: 2,
                    };
                    let same = match (cell.quarters(), seen.quarters()) {
                        (Some(a), Some(b)) => a
                            .into_iter()
                            .zip(b)
                            .all(|(a, b)| shade(a) == if b == 1 { ink } else { paper }),
                        _ => {
                            (cell.glyph, shade(cell.ink), shade(cell.paper)) == (glyph, ink, paper)
                        }
                    };
                    assert!(
                        same,
                        "{mode:?} {:?} {:?}/{:?} frame {tick} cell {},{}: {cell:?} {:?} {:?} shows as {:?}",
                        config.scene,
                        config.record,
                        config.world,
                        i % usize::from(w),
                        i / usize::from(w),
                        shade(cell.ink),
                        shade(cell.paper),
                        (glyph, ink, paper),
                    );
                }
            }
        }
    }

    #[test]
    fn strips_keep_every_cell_looking_the_same() {
        let inks = [shade(0, 1.0), shade(1, 0.5), shade(2, 1.0), INK];
        let glyphs = [' ', '█', '▀', '▄', '▌', '▐', '▚', '▞', '▛', '▗', 'A', '·'];
        let look = |cell: Cell| {
            let plain = |ink: Ink| if ink == VOID { INK } else { ink };
            match cell.quarters() {
                Some(quarters) => (' ', quarters.map(plain)),
                None if plain(cell.ink) == plain(cell.paper) => (' ', [plain(cell.ink); 4]),
                None => (
                    cell.glyph,
                    [cell.ink, cell.ink, cell.paper, cell.paper].map(plain),
                ),
            }
        };
        for seed in 0..400 {
            let mut state = seed * 7919 + 13_u32;
            let mut pick = |count: usize| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 16) as usize % count
            };
            // Few colours make long strips, many make short ones.
            let (colors, shapes) = (pick(3) + 2, pick(11) + 2);
            let mut row: Vec<Cell> = (0..60)
                .map(|_| Cell {
                    glyph: glyphs[pick(shapes)],
                    ink: inks[pick(colors.min(3))],
                    paper: inks[pick(colors)],
                })
                .collect();
            let before: Vec<_> = row.iter().map(|&cell| look(cell)).collect();
            weave(&mut row, VOID);
            let after: Vec<_> = row.iter().map(|&cell| look(cell)).collect();
            assert_eq!(before, after, "seed {seed}");
        }
    }

    #[test]
    fn folds_of_two_colours_share_one_style() {
        let (dark, light) = (shade(0, 0.5), shade(0, 1.0));
        let mut row: Vec<Cell> = (0..80)
            .map(|x| match x % 5 {
                0 | 1 => Cell::solid(dark),
                2 | 3 => Cell::solid(light),
                _ => Cell {
                    glyph: '▌',
                    ink: dark,
                    paper: light,
                },
            })
            .collect();
        weave(&mut row, VOID);
        let style = |cell: &Cell| (cell.ink, cell.paper);
        assert!(row.iter().all(|cell| style(cell) == style(&row[0])));
    }

    #[test]
    fn dissolve_runs_from_nothing_to_the_whole_picture() {
        let mut frame = Frame::new(40, 12);
        let fill = |frame: &mut Frame| {
            for cell in &mut frame.cells {
                *cell = Cell::solid(shade(0, 1.0));
            }
        };
        fill(&mut frame);
        frame.dissolve(0.0);
        assert_eq!(frame.occupied(), 0);
        fill(&mut frame);
        frame.dissolve(0.5);
        let half = frame.occupied();
        assert!(half > 60 && half < 440, "{half}");
        fill(&mut frame);
        frame.dissolve(1.0);
        assert_eq!(frame.occupied(), 480);
    }

    #[test]
    fn quarter_specks_share_cells_and_keep_the_picture_behind_them() {
        let (sky, star) = (shade(3, 0.5), shade(4, 1.0));
        let mut frame = Frame::new(1, 1);
        frame.set(0, 0, Cell::solid(sky));
        frame.speck(0, 0, star);
        assert_eq!(
            frame.cells[0],
            Cell {
                glyph: '▘',
                ink: star,
                paper: sky
            }
        );
        frame.speck(1, 1, star);
        assert_eq!(
            frame.cells[0],
            Cell {
                glyph: '▚',
                ink: star,
                paper: sky
            }
        );
        frame.over(0, 0, 'x', star);
        assert_eq!(
            frame.cells[0],
            Cell {
                glyph: 'x',
                ink: star,
                paper: sky
            }
        );
    }

    #[test]
    fn faint_changes_wait_their_turn_but_always_arrive() {
        let colors = palette(Palette::MochaDark, ColorMode::TrueColor);
        let mut renderer = Renderer::new(12, 1);
        renderer.sync = false;
        let mut frame = Frame::new(12, 1);
        frame.set(4, 0, Cell::solid(shade(0, 0.30)));
        renderer.encode(&frame, &colors);
        renderer.patient = true;
        frame.set(4, 0, Cell::solid(shade(0, 0.48)));
        let sent = (0..3)
            .filter(|_| {
                renderer.bytes.clear();
                renderer.encode(&frame, &colors);
                !renderer.bytes.is_empty()
            })
            .count();
        assert_eq!(sent, 1);
        frame.set(4, 0, Cell::solid(shade(4, 1.0)));
        renderer.bytes.clear();
        renderer.encode(&frame, &colors);
        assert!(!renderer.bytes.is_empty());
    }

    #[test]
    fn neighbours_that_look_alike_share_one_colour_run() {
        let colors = palette(Palette::MochaDark, ColorMode::TrueColor);
        let mut renderer = Renderer::new(24, 1);
        renderer.sync = false;
        let mut frame = Frame::new(24, 1);
        for x in 0..24 {
            frame.set(x, 0, Cell::solid(shade(1, 0.10 + 0.04 * (x % 2) as f32)));
        }
        renderer.encode(&frame, &colors);
        let text = String::from_utf8_lossy(&renderer.bytes).into_owned();
        assert_eq!(
            text.matches("[48;2").count(),
            2,
            "one background, one run: {text:?}"
        );
    }
}
