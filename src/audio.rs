use std::{
    env, fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::config::{AudioInput, Config};

pub const BANDS: usize = 64;
/// Where the bass ends and the treble begins.
const LOW: usize = BANDS / 4;
const HIGH: usize = BANDS * 21 / 32;
const ANALYSIS_FPS: f32 = 30.0;
const RAW_MAX: u16 = 1000;
const FRAME_LIMIT: usize = BANDS * 5 + 8;

/// One value for each band, all zero to begin with.
#[derive(Clone, Copy)]
pub struct Levels([f32; BANDS]);

impl Default for Levels {
    fn default() -> Self {
        Self([0.0; BANDS])
    }
}

impl std::ops::Deref for Levels {
    type Target = [f32; BANDS];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Levels {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Signal {
    pub bands: [f32; BANDS],
    pub bass: f32,
    pub mids: f32,
    pub treble: f32,
    pub energy: f32,
    pub beat: f32,
    pub presence: f32,
}

impl Default for Signal {
    fn default() -> Self {
        Self {
            bands: [0.0; BANDS],
            bass: 0.0,
            mids: 0.0,
            treble: 0.0,
            energy: 0.0,
            beat: 0.0,
            presence: 0.0,
        }
    }
}

#[derive(Default)]
struct Analysis {
    signal: Signal,
    peaks: Levels,
    fast: f32,
    slow: f32,
    loud: u16,
    quiet: u16,
    live: bool,
}

fn approach(current: f32, target: f32, attack: f32, release: f32) -> f32 {
    current + (target - current) * if target > current { attack } else { release }
}

impl Analysis {
    fn update(&mut self, raw: [f32; BANDS]) -> Signal {
        let peak = raw.into_iter().fold(0.0, f32::max);
        let threshold = if self.live { 0.002 } else { 0.006 };
        if peak > threshold {
            self.loud = self.loud.saturating_add(1);
            self.quiet = 0;
        } else {
            self.quiet = self.quiet.saturating_add(1);
            self.loud = 0;
        }
        if self.loud >= 3 {
            self.live = true;
        }
        if self.quiet >= 18 {
            self.live = false;
        }

        for ((band, peak), sample) in self
            .signal
            .bands
            .iter_mut()
            .zip(self.peaks.iter_mut())
            .zip(raw)
        {
            *peak = (*peak * 0.994).max(sample).max(0.035);
            let target = if self.live && sample > 0.002 {
                (sample / *peak).sqrt()
            } else {
                0.0
            };
            *band = approach(*band, target, 0.46, 0.19);
        }
        let mean = |bands: &[f32]| bands.iter().sum::<f32>() / bands.len() as f32;
        self.signal.bass = mean(&self.signal.bands[..LOW]);
        self.signal.mids = mean(&self.signal.bands[LOW..HIGH]);
        self.signal.treble = mean(&self.signal.bands[HIGH..]);
        self.signal.energy = mean(&self.signal.bands);
        let impulse =
            (mean(&raw[..LOW]) * 0.62 + mean(&raw[LOW..HIGH]) * 0.29 + mean(&raw[HIGH..]) * 0.09)
                .sqrt();
        self.fast = approach(self.fast, impulse, 0.62, 0.32);
        self.slow = approach(self.slow, impulse, 0.072, 0.055);
        let transient = ((self.fast - self.slow) * 3.9 - 0.028).clamp(0.0, 1.0);
        self.signal.beat = (self.signal.beat * 0.76).max(if self.live { transient } else { 0.0 });
        self.signal.presence = approach(self.signal.presence, f32::from(self.live), 0.13, 0.095);
        self.signal
    }
}

fn parse_frame(line: &[u8]) -> Option<[f32; BANDS]> {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let line = line.strip_suffix(b";").unwrap_or(line);
    let mut tokens = line.split(|byte| *byte == b';');
    let mut result = [0.0; BANDS];
    for band in &mut result {
        let token = tokens.next()?;
        if token.is_empty() || token.len() > 4 {
            return None;
        }
        let mut value = 0;
        for byte in token {
            if !byte.is_ascii_digit() {
                return None;
            }
            value = value * 10 + u16::from(byte - b'0');
        }
        if value > RAW_MAX {
            return None;
        }
        *band = f32::from(value) / f32::from(RAW_MAX);
    }
    tokens.next().is_none().then_some(result)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Status {
    #[default]
    Off,
    Starting,
    Waiting,
    Missing,
    Setup,
    Permission,
    Unsupported,
    Disconnected,
    Failed,
}

#[derive(Clone, Copy, Default)]
struct Sample {
    signal: Signal,
    updated: Option<Instant>,
    status: Status,
}

fn read_frames(mut pipe: impl Read, mut on_frame: impl FnMut(Signal)) {
    let mut buf = [0; 2048];
    let mut line = [0; FRAME_LIMIT];
    let mut used = 0;
    let mut analysis = Analysis::default();
    loop {
        match pipe.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                for &byte in &buf[..n] {
                    if byte == b'\n' {
                        if used <= line.len()
                            && let Some(raw) = parse_frame(&line[..used])
                        {
                            on_frame(analysis.update(raw));
                        }
                        used = 0;
                    } else if used <= line.len() {
                        if used < line.len() {
                            line[used] = byte;
                        }
                        used += 1;
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Capture {
    input: AudioInput,
    device: String,
    setup: bool,
}

#[derive(Clone, Copy)]
struct Source<'a> {
    method: &'static str,
    source: &'a str,
}

impl Capture {
    fn from(config: &Config) -> Option<Self> {
        config.audio.then(|| Self {
            input: config.audio_input,
            setup: config.audio_setup,
            device: if config.audio_input == AudioInput::Loopback {
                config.loopback_device.clone()
            } else {
                String::new()
            },
        })
    }

    fn sources(&self, modern: bool) -> Vec<Source<'_>> {
        let pipewire = Source {
            method: "pipewire",
            source: "auto",
        };
        let pulse = Source {
            method: "pulse",
            source: "auto",
        };
        match (env::consts::OS, self.input) {
            ("macos", AudioInput::Auto) if modern => vec![Source {
                method: "coreaudio",
                source: "tap",
            }],
            ("macos", AudioInput::Loopback) if valid_device(&self.device) => vec![Source {
                method: "coreaudio",
                source: &self.device,
            }],
            ("linux", AudioInput::Auto) if modern => vec![pipewire, pulse],
            ("linux", AudioInput::Auto | AudioInput::Pulse) => vec![pulse],
            ("linux", AudioInput::Pipewire) if modern => vec![pipewire],
            ("windows", AudioInput::Auto) if modern => vec![Source {
                method: "winscap",
                source: "auto",
            }],
            _ => Vec::new(),
        }
    }
}

fn valid_device(name: &str) -> bool {
    // Only accept explicitly named virtual output loopback devices and safe INI values.
    let known = name.starts_with("BlackHole ")
        || name.starts_with("Soundflower (")
        || matches!(
            name,
            "Background Music" | "Background Music (UI Sounds)" | "Loopback Audio"
        );
    known
        && name.len() <= 72
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ()-_.+".contains(&b))
}

fn cava_path() -> Option<PathBuf> {
    let name = if cfg!(windows) { "cava.exe" } else { "cava" };
    let env_path = env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<_> = env::split_paths(&env_path).collect();
    if cfg!(target_os = "macos") {
        paths.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    paths
        .into_iter()
        .map(|dir| dir.join(name))
        .find_map(|path| {
            let metadata = path.metadata().ok()?;
            if !metadata.is_file() {
                return None;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if metadata.permissions().mode() & 0o111 == 0 {
                    return None;
                }
            }
            if path.is_absolute() {
                Some(path)
            } else {
                env::current_dir().ok().map(|dir| dir.join(path))
            }
        })
}

fn command(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn version(path: &Path, cancelled: impl Fn() -> bool) -> Option<String> {
    let mut output = tempfile::tempfile().ok()?;
    let mut child = command(path)
        .arg("-v")
        .stdout(output.try_clone().ok()?)
        .spawn()
        .ok()?;
    let until = Instant::now() + Duration::from_millis(1250);
    let success = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < until && !cancelled() => {
                thread::sleep(Duration::from_millis(12))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    if !success {
        return None;
    }
    output.seek(SeekFrom::Start(0)).ok()?;
    let mut bytes = [0; 128];
    let len = output.read(&mut bytes).ok()?;
    let line = std::str::from_utf8(&bytes[..len])
        .ok()?
        .lines()
        .next()?
        .trim();
    line.strip_prefix("cava ")
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_graphic()))
        .map(str::to_owned)
}

fn modern(version: Option<&str>) -> bool {
    version
        .and_then(|v| v.split('.').next())
        .and_then(|v| v.parse::<u32>().ok())
        .is_some_and(|v| v >= 1)
}

fn cava_config(source: Source<'_>) -> String {
    format!(
        "[general]\nbars = {BANDS}\nframerate = {ANALYSIS_FPS}\nautosens = 0\nsensitivity = 100\nsleep_timer = 0\nlive_config = 0\n\
         [input]\nmethod = {}\nsource = {}\n\
         [output]\nmethod = raw\nraw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = {RAW_MAX}\nchannels = mono\nmono_option = average\n\
         [smoothing]\nnoise_reduction = 0\n",
        source.method, source.source
    )
}

// A wrapper around CAVA can leave another process holding its pipes. On Unix
// poll lets the readers notice shutdown even if that process never writes.
#[cfg(unix)]
struct CapturePipe<T>(T, Arc<AtomicBool>, bool);

#[cfg(unix)]
impl<T: Read + std::os::fd::AsRawFd> Read for CapturePipe<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut fd = libc::pollfd {
            fd: self.0.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        loop {
            // Drain bytes already in the pipe, including the final diagnostic.
            let stopping = self.1.load(Ordering::Relaxed);
            if stopping && std::mem::replace(&mut self.2, true) {
                return Ok(0);
            }
            let ready = unsafe { libc::poll(&mut fd, 1, if stopping { 0 } else { 48 }) };
            if ready > 0 {
                return self.0.read(buf);
            }
            if ready < 0 {
                return Err(io::Error::last_os_error());
            }
            if stopping {
                return Ok(0);
            }
        }
    }
}

fn capture_pipe<T: Read + Send + CaptureHandle>(
    pipe: T,
    stop: Arc<AtomicBool>,
) -> impl Read + Send {
    #[cfg(unix)]
    return CapturePipe(pipe, stop, false);
    #[cfg(windows)]
    {
        let _ = stop;
        pipe
    }
}

#[cfg(unix)]
use std::os::fd::AsRawFd as CaptureHandle;
#[cfg(windows)]
use std::os::windows::io::AsRawHandle as CaptureHandle;

fn finish_reader<T>(worker: JoinHandle<T>) -> Option<T> {
    let deadline = Instant::now() + Duration::from_millis(95);
    while !worker.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(2));
    }
    worker.is_finished().then(|| worker.join().ok()).flatten()
}

struct Backend {
    child: Child,
    reader: Option<JoinHandle<()>>,
    errors: Option<JoinHandle<String>>,
    stop: Arc<AtomicBool>,
    _home: tempfile::TempDir,
    started: Instant,
}

impl Backend {
    fn start(path: &Path, source: Source<'_>, sample: Arc<Mutex<Sample>>) -> io::Result<Self> {
        let home = tempfile::Builder::new().prefix("null-audio-").tempdir()?;
        let config = home.path().join("cava.ini");
        fs::write(&config, cava_config(source))?;
        // CAVA may create default shaders and themes even when it reads a custom config.
        let child = command(path)
            .args(["-p"])
            .arg(config)
            .env("XDG_CONFIG_HOME", home.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut backend = Self {
            child,
            reader: None,
            errors: None,
            stop: Arc::default(),
            _home: home,
            started: Instant::now(),
        };
        let errors = capture_pipe(
            backend.child.stderr.take().expect("piped stderr"),
            Arc::clone(&backend.stop),
        );
        backend.errors = Some(
            thread::Builder::new()
                .name("cava-stderr".into())
                .spawn(move || read_diagnostic(errors))?,
        );
        let pipe = capture_pipe(
            backend.child.stdout.take().expect("piped stdout"),
            Arc::clone(&backend.stop),
        );
        backend.reader = Some(
            thread::Builder::new()
                .name("cava-raw".into())
                .spawn(move || {
                    read_frames(pipe, |signal| {
                        *sample.lock().unwrap() = Sample {
                            signal,
                            updated: Some(Instant::now()),
                            status: Status::Waiting,
                        };
                    });
                })?,
        );
        Ok(backend)
    }

    fn stop_with_reason(mut self, had_data: bool) -> Status {
        let reader = self.errors.take();
        drop(self);
        let detail = reader.and_then(finish_reader).unwrap_or_default();
        classify_error(&detail, had_data)
    }

    fn failed(&mut self, updated: Option<Instant>) -> bool {
        self.reader.as_ref().is_some_and(JoinHandle::is_finished)
            || !matches!(self.child.try_wait(), Ok(None))
            || updated.unwrap_or(self.started).elapsed() > Duration::from_secs(6)
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        #[cfg(unix)]
        if matches!(self.child.try_wait(), Ok(None)) {
            // Ask CAVA to release its audio device and tap before forcing it to stop.
            // This PID is owned by this Child and has not been reaped.
            unsafe { libc::kill(self.child.id() as libc::pid_t, libc::SIGTERM) };
            let until = Instant::now() + Duration::from_millis(240);
            while Instant::now() < until && matches!(self.child.try_wait(), Ok(None)) {
                thread::sleep(Duration::from_millis(12));
            }
        }
        if matches!(self.child.try_wait(), Ok(None) | Err(_)) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        self.stop.store(true, Ordering::Relaxed);
        if let Some(reader) = self.reader.take() {
            let _ = finish_reader(reader);
        }
        if let Some(errors) = self.errors.take() {
            let _ = finish_reader(errors);
        }
    }
}

fn read_diagnostic(mut pipe: impl Read) -> String {
    let mut buffer = [0; 512];
    let mut head = Vec::with_capacity(2048);
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => head.extend_from_slice(&buffer[..n.min(2048 - head.len())]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&head).into_owned()
}

fn classify_error(detail: &str, had_data: bool) -> Status {
    let detail = detail.to_ascii_lowercase();
    if ["permission", "not permitted", "access denied"]
        .iter()
        .any(|word| detail.contains(word))
    {
        Status::Permission
    } else if [
        "not supported",
        "not compiled",
        "requires macos",
        "unsupported",
        "not an available input",
    ]
    .iter()
    .any(|word| detail.contains(word))
    {
        Status::Unsupported
    } else if had_data {
        Status::Disconnected
    } else {
        Status::Failed
    }
}

#[derive(Default)]
struct Link {
    request: Mutex<Option<Option<Capture>>>,
    sample: Arc<Mutex<Sample>>,
    stop: AtomicBool,
}

/// A song nobody wrote: kick, snare, hats, a bassline, chords and an arpeggio,
/// placed on the same scale as the real bands. It is what the scenes play to
/// when there is nothing to hear, so it has to look like music.
pub(crate) fn simulated_signal(time: f32, seed: f32) -> Signal {
    use std::f32::consts::TAU;
    /// Roots of the bassline, one for each bar, as places along the bands.
    const ROOTS: [f32; 4] = [0.085, 0.115, 0.070, 0.100];
    /// Steps of the arpeggio above its root.
    const STEPS: [f32; 8] = [0.0, 0.055, 0.095, 0.055, 0.135, 0.095, 0.055, 0.175];

    let beat = time * 1.92;
    // A struck note: a short attack and a tail that is silent by the next one.
    let strike = |phase: f32, tail: f32| {
        (phase * 60.0).min(1.0) * (-phase * tail).exp() * (1.0 - phase).max(0.0)
    };
    let kick = strike(beat.fract(), 7.0);
    let snare = if (beat as u32).is_multiple_of(2) {
        0.0
    } else {
        strike(beat.fract(), 9.0)
    };
    let hat = strike((beat * 2.0).fract(), 9.5);
    let lift = (beat / 16.0 * TAU + seed).sin() * 0.5 + 0.5;
    let root = ROOTS[(beat / 4.0) as usize % ROOTS.len()];
    let bass = strike((beat * 2.0 + 0.5).fract(), 2.6);
    let half = beat * 2.0;
    let pluck = strike(half.fract(), 4.0);
    let held = strike((half.fract() + 1.0) * 0.5, 2.0);
    let note = |step: usize| 0.38 + root + STEPS[step % STEPS.len()];
    let (now, before) = (note(half as usize), note(half as usize + STEPS.len() - 1));
    let swell = 0.55 + 0.45 * (beat * TAU / 8.0).sin();
    let bands = std::array::from_fn(|i| {
        let x = i as f32 / (BANDS - 1) as f32;
        let peak = |at: f32, width: f32| (-((x - at) / width).powi(2)).exp();
        let grain = (crate::scene::hash(i as u32 * 131 + (beat * 8.0) as u32) & 255) as f32 / 255.0;
        let low = peak(0.02, 0.075) * (0.10 + kick * 0.86)
            + peak(root, 0.020) * (0.16 + bass * 0.62)
            + peak(root * 2.0, 0.018) * bass * 0.34;
        let chord = [0.0, 0.07, 0.12, 0.19]
            .iter()
            .map(|up| peak(0.24 + root + up, 0.013))
            .sum::<f32>()
            * (0.16 + swell * 0.30);
        let lead = (peak(now, 0.014) + peak(now + 0.14, 0.012) * 0.5) * pluck * (0.50 + lift * 0.3)
            + peak(before, 0.016) * held * 0.30;
        let noise = crate::canvas::smooth(0.30, 0.55, x) * snare * (0.20 + grain * 0.34)
            + crate::canvas::smooth(0.66, 0.90, x) * hat * (0.14 + grain * 0.36);
        (0.012 + low + chord + lead + noise).min(1.0)
    });
    let mean = |values: &[f32]| values.iter().sum::<f32>() / values.len() as f32;
    Signal {
        bass: (mean(&bands[..LOW]) * 1.8).min(1.0),
        mids: (mean(&bands[LOW..HIGH]) * 1.8).min(1.0),
        treble: (mean(&bands[HIGH..]) * 1.8).min(1.0),
        energy: (mean(&bands) * 1.7).min(1.0),
        beat: (kick * (0.86 + lift * 0.14) + snare * 0.30 + hat * 0.06).min(1.0),
        presence: 1.0,
        bands,
    }
}

#[derive(Default)]
struct SourceMix {
    simulation: bool,
    clock: f32,
    live: bool,
    quiet: f32,
}

impl SourceMix {
    fn choose(&mut self, live: Option<Signal>, dt: f32, seed: f32) -> (Signal, bool) {
        let presence = live.map_or(0.0, |signal| signal.presence);
        match presence {
            p if p >= if self.live { 0.27 } else { 0.56 } => {
                self.live = true;
                self.quiet = 0.0;
            }
            _ if self.live => {
                self.quiet += dt;
                if self.quiet >= 0.85 || live.is_none() {
                    self.live = false;
                }
            }
            _ => {}
        }
        if self.simulation && !self.live {
            // 1,040 beats align the phrase, harmony and drum patterns.
            self.clock = (self.clock + dt) % (1040.0 / 1.92);
            (simulated_signal(self.clock, seed), true)
        } else {
            (live.unwrap_or_default(), false)
        }
    }
}

#[derive(Default)]
pub struct Audio {
    wanted: Option<Capture>,
    link: Arc<Link>,
    worker: Option<JoinHandle<()>>,
    last: Sample,
    displayed: Signal,
    mix: SourceMix,
    seed: f32,
}

impl Audio {
    pub fn new(seed: u32) -> Self {
        let mut audio = Self::default();
        audio.seed = (seed % 360) as f32 * (std::f32::consts::PI / 180.0);
        audio
    }

    pub fn toggle_simulation(&mut self) -> bool {
        self.mix.simulation = !self.mix.simulation;
        self.mix.simulation
    }

    pub fn configure(&mut self, config: &Config, playing: bool) {
        let wanted = if playing { Capture::from(config) } else { None };
        if self.wanted == wanted {
            return;
        }
        self.wanted = wanted.clone();
        *self.link.request.lock().unwrap() = Some(wanted);
        let link = Arc::clone(&self.link);
        if self.worker.is_none() {
            self.worker = thread::Builder::new()
                .name("cava-control".into())
                .spawn(move || manage(&link))
                .ok();
        }
        if let Some(worker) = &self.worker {
            worker.thread().unpark();
        } else {
            self.last.status = Status::Failed;
        }
    }

    pub fn retry(&mut self, config: &Config) {
        self.wanted = None;
        self.configure(config, true);
    }

    pub fn sample(&mut self, dt: f32, sensitivity: u8) -> (Signal, &'static str) {
        let enabled = self.wanted.is_some();
        if let Ok(latest) = self.link.sample.try_lock() {
            self.last = *latest;
        }
        let fresh = enabled
            && self
                .last
                .updated
                .is_some_and(|at| at.elapsed() < Duration::from_millis(350));
        let (target, simulated) = self
            .mix
            .choose(fresh.then_some(self.last.signal), dt, self.seed);
        if target.presence == 0.0 && self.displayed.presence < 0.001 {
            self.displayed = Signal::default();
        }
        let gain = f32::from(sensitivity) * 0.01;
        let attack = 1.0 - (-dt * 27.0).exp();
        let release = 1.0 - (-dt * 14.0).exp();
        let smooth = |from: f32, to: f32| approach(from, to, attack, release);
        for (band, input) in self.displayed.bands.iter_mut().zip(target.bands) {
            *band = smooth(*band, (input * gain).min(1.0));
        }
        self.displayed.bass = smooth(self.displayed.bass, (target.bass * gain).min(1.0));
        self.displayed.mids = smooth(self.displayed.mids, (target.mids * gain).min(1.0));
        self.displayed.treble = smooth(self.displayed.treble, (target.treble * gain).min(1.0));
        self.displayed.energy = smooth(self.displayed.energy, (target.energy * gain).min(1.0));
        self.displayed.beat = smooth(self.displayed.beat, (target.beat * gain).min(1.0));
        self.displayed.presence = smooth(self.displayed.presence, target.presence);

        let status = if simulated {
            "AUDIO SIMULATED"
        } else {
            self.backend_status()
        };
        (self.displayed, status)
    }

    pub fn backend_status(&self) -> &'static str {
        if self.wanted.is_none() {
            return "AMBIENT / AUDIO OFF";
        }
        if self.mix.live {
            return "AUDIO LIVE";
        }
        match self.last.status {
            Status::Off | Status::Starting => "AUDIO STARTING",
            Status::Waiting => "AMBIENT / LISTENING",
            Status::Missing => "AMBIENT / NO CAVA",
            Status::Setup => "AUDIO SETUP / Ctrl+A IN SETTINGS",
            Status::Permission => "AUDIO PERMISSION REQUIRED",
            Status::Unsupported => "AUDIO BACKEND UNSUPPORTED",
            Status::Disconnected => "AUDIO DISCONNECTED",
            Status::Failed => "AUDIO BACKEND FAILED",
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.link.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

fn manage(link: &Link) {
    let mut backend: Option<Backend> = None;
    let mut capture = None;
    let mut path = None;
    let mut modern_build = false;
    let mut attempt = 0;
    let mut failure = Status::Failed;
    loop {
        if link.stop.load(Ordering::Relaxed) {
            break;
        }
        let request = link.request.lock().unwrap().take();
        if let Some(request) = request {
            backend.take();
            capture = request;
            attempt = 0;
            failure = Status::Failed;
            path = None;
            if capture.is_some() {
                *link.sample.lock().unwrap() = Sample {
                    status: Status::Starting,
                    ..Sample::default()
                };
                if cfg!(target_os = "macos")
                    && capture
                        .as_ref()
                        .is_some_and(|capture| capture.input == AudioInput::Auto && !capture.setup)
                {
                    link.sample.lock().unwrap().status = Status::Setup;
                    thread::park();
                    continue;
                }
                path = cava_path();
                if let Some(p) = &path {
                    let installed = version(p, || {
                        link.stop.load(Ordering::Relaxed) || link.request.lock().unwrap().is_some()
                    });
                    modern_build = modern(installed.as_deref());
                    if link.stop.load(Ordering::Relaxed) || link.request.lock().unwrap().is_some() {
                        continue;
                    }
                } else {
                    link.sample.lock().unwrap().status = Status::Missing;
                }
            } else {
                *link.sample.lock().unwrap() = Sample::default();
            }
        }

        if let Some((capture, path)) = capture.as_ref().zip(path.as_ref()) {
            let updated = link.sample.lock().unwrap().updated;
            if backend
                .as_mut()
                .is_some_and(|backend| backend.failed(updated))
            {
                failure = backend
                    .take()
                    .expect("running backend")
                    .stop_with_reason(updated.is_some());
            }
            if backend.is_none() {
                *link.sample.lock().unwrap() = Sample {
                    status: Status::Starting,
                    ..Sample::default()
                };
                let sources = capture.sources(modern_build);
                if sources.is_empty() {
                    failure = Status::Unsupported;
                }
                for source in sources.into_iter().skip(attempt) {
                    attempt += 1;
                    if let Ok(child) = Backend::start(path, source, Arc::clone(&link.sample)) {
                        backend = Some(child);
                        break;
                    }
                }
                if backend.is_none() {
                    link.sample.lock().unwrap().status = failure;
                }
            }
        }

        if backend.is_some() {
            thread::park_timeout(Duration::from_millis(80));
        } else {
            thread::park();
        }
    }
}

pub fn doctor(config: &Config) {
    let installed = cava_path();
    let version = installed
        .as_deref()
        .and_then(|path| version(path, || false));
    match (&installed, &version) {
        (Some(path), Some(version)) => println!("CAVA      {version} ({})", path.display()),
        (Some(path), None) => println!("CAVA      found, version unavailable ({})", path.display()),
        (None, _) => println!("CAVA      missing from PATH and standard Homebrew locations"),
    }
    let supported = match env::consts::OS {
        "macos" => {
            "Core Audio Tap (CAVA 1.0+, macOS 14.2+, system audio permission), named virtual loopback"
        }
        "linux" => "PipeWire sink monitor (CAVA 1.0+), PulseAudio default sink monitor",
        "windows" => "WASAPI default output loopback (CAVA 1.0+)",
        _ => "ambient scenes",
    };
    println!("Capture   {supported}");
    if let Some(capture) = Capture::from(config) {
        let sources = capture.sources(modern(version.as_deref()));
        if sources.is_empty() {
            println!("Audio     ambient until a compatible capture source is available");
        } else {
            let configured: Vec<_> = sources
                .iter()
                .map(|source| format!("{}/{}", source.method, source.source))
                .collect();
            println!("Audio     {}", configured.join(" or "));
            if cfg!(target_os = "macos") && capture.input == AudioInput::Auto {
                println!(
                    "Setup     {}",
                    if capture.setup {
                        "enabled; check live status in Settings"
                    } else {
                        "enable System Audio Recording Only, then press Ctrl+A in Settings and save"
                    }
                );
            }
        }
    } else {
        println!("Audio     disabled");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulation_works_without_capture_and_respects_sensitivity() {
        let mut audio = Audio::new(41);
        let disabled = Config {
            audio: false,
            ..Config::default()
        };
        audio.configure(&disabled, true);
        assert!(audio.worker.is_none());
        assert_eq!(audio.sample(0.016, 100).1, "AMBIENT / AUDIO OFF");
        assert!(audio.toggle_simulation());
        let (signal, status) = audio.sample(0.10, 50);
        assert_eq!(status, "AUDIO SIMULATED");
        assert!(signal.presence > 0.7 && signal.bass > 0.1 && signal.bass < 0.5);
        assert!(audio.worker.is_none());
        assert!(!audio.toggle_simulation());
        for _ in 0..50 {
            audio.sample(0.016, 100);
        }
        assert_eq!(audio.displayed.presence, 0.0);
        assert_eq!(audio.displayed.energy, 0.0);
    }

    #[test]
    fn fresh_live_audio_takes_priority_and_quiet_passages_do_not_switch_sources() {
        let mut mix = SourceMix {
            simulation: true,
            ..SourceMix::default()
        };
        assert!(mix.choose(None, 0.05, 0.4).1);
        let live = Signal {
            bands: [0.27; BANDS],
            presence: 0.75,
            ..Signal::default()
        };
        let (first, simulated) = mix.choose(Some(live), 0.05, 0.4);
        assert!(!simulated && first.bands == live.bands);
        let quiet = Signal {
            presence: 0.12,
            ..Signal::default()
        };
        for _ in 0..7 {
            assert!(!mix.choose(Some(quiet), 0.10, 0.4).1);
        }
        assert!(!mix.choose(Some(live), 0.10, 0.4).1);
        for _ in 0..8 {
            assert!(!mix.choose(Some(quiet), 0.10, 0.4).1);
        }
        assert!(mix.choose(Some(quiet), 0.10, 0.4).1);
        assert!(!mix.choose(Some(live), 0.10, 0.4).1);
        assert!(mix.choose(None, 0.10, 0.4).1);
    }

    #[test]
    fn simulated_signal_is_bounded_rhythmic_and_reproducible() {
        let mut peaks: f32 = 0.0;
        for i in 0..2400 {
            let time = i as f32 / 90.0;
            let signal = simulated_signal(time, 0.85);
            assert_eq!(signal.bands, simulated_signal(time, 0.85).bands);
            assert!(
                signal
                    .bands
                    .into_iter()
                    .chain([
                        signal.bass,
                        signal.mids,
                        signal.treble,
                        signal.energy,
                        signal.beat,
                        signal.presence,
                    ])
                    .all(|value| (0.0..=1.0).contains(&value))
            );
            peaks = peaks.max(signal.beat);
        }
        assert!(peaks > 0.7);
        assert_ne!(
            simulated_signal(4.2, 0.2).bands,
            simulated_signal(4.2, 2.1).bands
        );
    }

    #[test]
    fn raw_frames_require_exactly_the_configured_bands() {
        let frame = format!("{}1000;\r", "500;".repeat(BANDS - 1));
        let result = parse_frame(frame.as_bytes()).unwrap();
        assert_eq!(result[0], 0.5);
        assert_eq!(result[BANDS - 1], 1.0);
        assert!(parse_frame(b"1;2;").is_none());
        assert!(parse_frame(format!("{}2;", frame.trim_end()).as_bytes()).is_none());
        assert!(parse_frame(format!("{}1001;", "0;".repeat(BANDS - 1)).as_bytes()).is_none());
    }

    #[test]
    fn backend_diagnostics_distinguish_permission_support_and_disconnect() {
        let source = format!("ERROR: AudioTap permissions missing!\n{}", "x".repeat(4096));
        let captured = read_diagnostic(source.as_bytes());
        assert_eq!(captured.len(), 2048);
        assert_eq!(classify_error(&captured, false), Status::Permission);
        assert_eq!(
            classify_error("requires macOS 14.2", false),
            Status::Unsupported
        );
        assert_eq!(classify_error("stream ended", true), Status::Disconnected);
        assert_eq!(classify_error("stream ended", false), Status::Failed);
    }

    #[test]
    fn quiet_and_midrange_audio_are_detected() {
        let mut analysis = Analysis::default();
        let mut raw = [0.0; BANDS];
        raw[LOW + 2] = 0.008;
        for _ in 0..6 {
            analysis.update(raw);
        }
        assert!(analysis.signal.presence > 0.25);
        raw[LOW..HIGH].fill(0.19);
        let pulse = analysis.update(raw);
        assert_eq!(pulse.bass, 0.0);
        assert!(pulse.beat > 0.1);
    }

    #[test]
    fn reader_recovers_after_startup_text_and_oversized_lines() {
        let input = format!(
            "cava boot\n{}\n{}\n",
            "9".repeat(FRAME_LIMIT + 90),
            "200;".repeat(BANDS)
        );
        let mut frames = 0;
        read_frames(input.as_bytes(), |_| frames += 1);
        assert_eq!(frames, 1);
    }

    #[test]
    fn silence_has_hysteresis_and_releases_smoothly() {
        let mut analysis = Analysis::default();
        for _ in 0..2 {
            assert_eq!(analysis.update([0.5; BANDS]).presence, 0.0);
        }
        assert!(analysis.update([0.5; BANDS]).presence > 0.0);
        assert!(analysis.update([0.0; BANDS]).presence > 0.13);
        for _ in 0..100 {
            analysis.update([0.0; BANDS]);
        }
        assert!(analysis.signal.presence < 0.001);
        assert!(analysis.signal.energy < 0.001);
    }

    #[test]
    fn generated_sources_never_fall_back_to_default_input() {
        assert!(valid_device("BlackHole 2ch"));
        assert!(!valid_device("BlackHole 2ch\nsource = auto_input"));
        assert!(!valid_device("auto_input"));
        let ini = cava_config(Source {
            method: "coreaudio",
            source: "tap",
        });
        assert!(ini.contains("source = tap\n"));
        assert!(ini.contains("raw_target = /dev/stdout"));
    }
}
