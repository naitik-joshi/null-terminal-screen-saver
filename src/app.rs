use std::{
    fmt::Write as _,
    io,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crossterm::{
    event::{
        self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
    },
    terminal,
};

use crate::{
    audio::Audio,
    config::{Cli, Config, FrameRate, Mode, Store, step},
    cycle::Cycle,
    identity::Typography,
    information::Information,
    metrics::FrameReport,
    scene::{Look, Rng, SceneFrame, Scenes},
    settings::{Settings, SettingsAction},
    terminal::{Frame, Renderer, Terminal, viewport_origin},
    theme::{ColorMode, Colors, shade},
};

/// How long the old picture takes to leave and the new one to arrive.
const LEAVE: f32 = 0.20;
const ARRIVE: f32 = 0.46;
/// The pointer stops counting as present after resting this long.
const POINTER_REST: Duration = Duration::from_millis(2400);
const RESIZE_SETTLE: Duration = Duration::from_millis(45);

/// A scene change: the old picture dissolves in its own colours, then the new
/// one opens in its own.
enum Cut {
    Done,
    Leaving(Box<Config>, f32),
    Arriving(f32),
}

enum Flow {
    Continue,
    Quit,
}

struct App<'a> {
    cli: &'a Cli,
    store: Store,
    saved: Config,
    config: Config,
    rng: Rng,
    capture: Audio,
    scenes: Scenes,
    typography: Typography,
    info: Information,
    cycling: Cycle,
    settings: Option<Settings>,
    notice: Notice,
    size: (u16, u16),
    resizing: Option<(u16, u16, Instant)>,
    frame: Frame,
    renderer: Renderer,
    color_mode: ColorMode,
    look: Look,
    colors: Colors,
    cut: Cut,
    pointer: Option<(i32, i32)>,
    pointer_at: Instant,
    click: Option<(i32, i32)>,
    time: f32,
    last: Instant,
    next: Instant,
    pacing: Pacing,
    paused: bool,
    help: bool,
    /// Something outside the animation changed and needs drawing now.
    dirty: bool,
    /// A composed frame is waiting for the terminal to take the previous one.
    queued: bool,
    hud: Hud,
    report: Option<FrameReport>,
}

pub fn run(cli: &Cli, store: Store, saved: Config) -> io::Result<()> {
    let mut config = cli.apply(saved.clone());
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let mut rng = Rng::new(seed);
    if cli.shuffle || (config.shuffle && !cli.has_scene()) {
        config.scene = step(config.scene, (rng.next() % Mode::COUNT) as isize);
    }
    #[cfg(unix)]
    let waiter = crate::terminal::Waiter::new()?;

    // Restore the terminal first on early returns and during panic unwinding.
    let capture = Audio::new(seed);
    let mut screen = Terminal::enter()?;
    screen.mouse(config.mouse || config.exit_on_input);
    // Subscribe before sizing so an immediate resize cannot be missed.
    event::poll(Duration::ZERO)?;
    let size = terminal::size()?;
    let mut app = App::new(cli, store, saved, config, rng, capture, size, seed);
    app.capture.configure(&app.config, true);

    'session: loop {
        #[cfg(unix)]
        if waiter.quit.load(std::sync::atomic::Ordering::Relaxed) || crate::terminal::input_closed()
        {
            break;
        }
        let now = Instant::now();
        app.tick(now);
        // Compose against wall time. While bytes drain, keep only the latest
        // picture. The sequence in flight stays intact across a resize.
        let ready = app.renderer.ready(&screen)?;
        if let Some(report) = &mut app.report {
            report.completed(app.renderer.stats);
        }
        if app.resizing.is_none() && (app.dirty || (app.playing() && now >= app.next)) {
            app.compose(now);
        }
        if app.queued && ready && app.resizing.is_none() {
            app.renderer.patient = app.playing();
            let bytes = app.renderer.draw(&mut screen, &app.frame, &app.colors)?;
            if let Some(report) = &mut app.report {
                report.completed(app.renderer.stats);
                if bytes == 0 {
                    report.unchanged();
                }
            }
            app.queued = false;
        }

        let wait = app.deadline(now).saturating_duration_since(Instant::now());
        #[cfg(unix)]
        let input = waiter.wait(wait, app.renderer.in_flight().then(|| screen.fd()));
        #[cfg(windows)]
        let input = event::poll(wait)?;
        // Take everything that has arrived. Pointer motion comes in bursts, and
        // the reader ignores its buffer when asked to wait for no time at all.
        while input && event::poll(Duration::from_micros(40))? {
            if matches!(app.handle(event::read()?, now), Flow::Quit) {
                break 'session;
            }
        }
        screen.mouse(app.config.mouse || app.config.exit_on_input && app.settings.is_none());
    }
    drop(screen);
    let App {
        capture,
        report,
        renderer,
        ..
    } = app;
    drop(capture);
    if let Some(report) = report {
        report.write(renderer.stats)?;
    }
    Ok(())
}

impl<'a> App<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        cli: &'a Cli,
        store: Store,
        saved: Config,
        config: Config,
        rng: Rng,
        capture: Audio,
        size: (u16, u16),
        seed: u32,
    ) -> Self {
        let now = Instant::now();
        let color_mode = ColorMode::detect(config.ascii);
        let look = Look::of(&config);
        let settings = cli.settings.then(|| {
            let mut panel = Settings::new(&config);
            panel.message.clone_from(&store.warning);
            panel
        });
        Self {
            cli,
            rng,
            capture,
            scenes: Scenes::new(seed),
            typography: Typography::default(),
            info: Information::new(now, store.path.as_deref()),
            cycling: Cycle::default(),
            settings,
            notice: Notice::new(now, store.warning.as_deref()),
            size,
            resizing: None,
            frame: Frame::new(size.0, size.1),
            renderer: Renderer::new(size.0, size.1),
            color_mode,
            look,
            colors: Colors::new(&look.scheme(), color_mode),
            cut: Cut::Arriving(0.0),
            pointer: None,
            pointer_at: now,
            click: None,
            time: 0.0,
            last: now,
            next: now,
            pacing: Pacing::new(config.fps, now),
            paused: false,
            help: false,
            dirty: true,
            queued: false,
            hud: Hud::new(now),
            report: FrameReport::from_env(),
            store,
            saved,
            config,
        }
    }

    fn playing(&self) -> bool {
        !self.paused && !self.help
    }

    /// Settle resizes and refresh the slow information that is not animated.
    fn tick(&mut self, now: Instant) {
        if let Some((width, height, due)) = self.resizing
            && now >= due
        {
            self.resizing = None;
            if self.size != (width, height) {
                self.size = (width, height);
                self.frame.resize(width, height);
                self.renderer.resize(width, height);
                self.queued = false;
                let mode = ColorMode::detect(self.config.ascii);
                if mode != self.color_mode {
                    self.color_mode = mode;
                    self.recolor();
                }
            }
            self.cut = Cut::Done;
            self.dirty = true;
        }
        let opted_in = self.saved.weather
            && self.config.weather
            && self.saved.weather_location == self.config.weather_location;
        let playing = self.playing();
        if self.info.update(now, &self.config, opted_in) && !playing {
            self.dirty = true;
        }
        if self.notice.expire(now) && !playing {
            self.dirty = true;
        }
    }

    fn recolor(&mut self) {
        self.colors = Colors::new(&self.look.scheme(), self.color_mode);
        self.renderer.invalidate();
    }

    fn compose(&mut self, now: Instant) {
        let scheduled = self.playing() && now >= self.next;
        let coalesced = self.queued;
        let period = self.pacing.period();
        let missed = if scheduled {
            (now.duration_since(self.next).as_nanos() / period.as_nanos()).min(u128::from(u32::MAX))
                as u32
        } else {
            0
        };
        let logical = self.next + period * missed;
        let elapsed = if scheduled {
            let elapsed = logical.saturating_duration_since(self.last).as_secs_f32();
            self.last = logical;
            elapsed
        } else {
            0.0
        };
        let dt = elapsed.min(0.2);
        if scheduled {
            // Wrap before fractions of a second lose precision.
            self.time = if self.time + elapsed >= 32_768.0 {
                0.0
            } else {
                self.time + elapsed
            };
            if self.settings.is_none() {
                let before = self.config.clone();
                let locked = self.cli.variant_locked(self.config.scene);
                if self
                    .cycling
                    .tick(&mut self.config, elapsed.min(0.5), locked)
                {
                    self.leave(before);
                }
            }
        }

        let shown = match &mut self.cut {
            Cut::Done => 1.0,
            Cut::Leaving(_, progress) => {
                *progress += dt / LEAVE;
                let left = 1.0 - *progress;
                if left <= 0.0 {
                    self.cut = Cut::Arriving(0.0);
                    0.0
                } else {
                    left
                }
            }
            Cut::Arriving(progress) => {
                *progress += dt / ARRIVE;
                let shown = *progress;
                if shown >= 1.0 {
                    self.cut = Cut::Done;
                }
                shown
            }
        };
        let view = match &self.cut {
            Cut::Leaving(previous, _) => previous,
            _ => &self.config,
        };
        let look = Look::of(view);
        if look != self.look {
            self.look = look;
            self.colors = Colors::new(&look.scheme(), self.color_mode);
            self.renderer.invalidate();
        }

        let (audio, audio_status) = self.capture.sample(dt, self.config.sensitivity);
        let pointer = self
            .pointer
            .filter(|_| now.saturating_duration_since(self.pointer_at) < POINTER_REST);
        let context = SceneFrame {
            dt,
            time: self.time,
            config: view,
            audio,
            mouse: pointer,
            click: if scheduled { self.click.take() } else { None },
        };
        self.frame.clear();
        self.scenes.draw(&mut self.frame, &context);
        self.typography
            .draw(&mut self.frame, view.scene, view, self.time, audio);
        self.frame.dissolve(shown);

        self.info.draw(&mut self.frame, &self.config, now);
        let status = if self.paused { "PAUSED" } else { audio_status };
        self.hud.draw(
            &mut self.frame,
            &self.config,
            status,
            self.paused,
            now,
            &self.renderer,
        );
        self.notice.draw(&mut self.frame, &self.config, self.paused);
        if self.help {
            draw_help(&mut self.frame, self.config.ascii);
        }
        if let Some(panel) = &mut self.settings {
            panel.draw(&mut self.frame, &self.config, self.capture.backend_status());
        }
        if self.config.ascii {
            self.frame.flatten();
        }
        self.queued = true;
        if scheduled {
            let work = now.elapsed();
            if let Some(report) = &mut self.report {
                report.generated(now, work, coalesced, missed, self.renderer.stats);
                report.activity(audio.presence, pointer.is_some());
            }
            self.next = if self.pacing.observe(now, work, coalesced) {
                now + self.pacing.period()
            } else {
                logical + period
            };
        }
        self.dirty = false;
    }

    fn deadline(&self, now: Instant) -> Instant {
        let mut deadline = if self.dirty {
            now
        } else if self.playing() {
            self.next
        } else {
            now + Duration::from_secs(30)
        };
        if let Some(due) = self.info.deadline(&self.config) {
            deadline = deadline.min(due);
        }
        if !self.notice.text.is_empty() {
            deadline = deadline.min(self.notice.until);
        }
        if let Some((_, _, due)) = self.resizing {
            deadline = due;
        }
        deadline
    }

    /// Start a scene change away from what `before` was showing.
    fn leave(&mut self, before: Config) {
        if self.paused || self.settings.is_some() {
            self.cut = Cut::Done;
        } else if !matches!(self.cut, Cut::Leaving(..)) {
            self.cut = Cut::Leaving(Box::new(before), 0.0);
        }
    }

    fn resume(&mut self) {
        self.last = Instant::now();
        self.next = self.last;
        self.pacing.restart(self.last);
    }

    fn handle(&mut self, event: Event, now: Instant) -> Flow {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => return self.key(key),
            Event::Paste(text) => {
                if let Some(panel) = &mut self.settings {
                    panel.paste(&mut self.config, &text);
                    self.dirty = panel.editing();
                } else if self.config.exit_on_input && !self.help {
                    return Flow::Quit;
                }
            }
            Event::Mouse(mouse) => return self.mouse(mouse, now),
            Event::Resize(width, height)
                if (width, height) != self.size || self.resizing.is_some() =>
            {
                self.resizing = Some((width, height, Instant::now() + RESIZE_SETTLE));
                self.pointer = None;
            }
            _ => {}
        }
        Flow::Continue
    }

    fn mouse(&mut self, event: MouseEvent, now: Instant) -> Flow {
        if self.config.exit_on_input
            && self.settings.is_none()
            && !self.help
            && !matches!(event.kind, MouseEventKind::Up(_))
        {
            return Flow::Quit;
        }
        if self.config.mouse && self.resizing.is_none() {
            let origin = viewport_origin(self.size.0, self.size.1);
            let x = i32::from(event.column) - i32::from(origin.0);
            let y = i32::from(event.row) - i32::from(origin.1);
            let inside = (0..self.frame.w).contains(&x) && (0..self.frame.h).contains(&y);
            self.pointer_at = now;
            self.pointer = inside.then_some((x, y));
            if matches!(event.kind, MouseEventKind::Down(_)) && self.settings.is_none() {
                self.click = self.pointer;
            }
        }
        Flow::Continue
    }

    fn key(&mut self, key: KeyEvent) -> Flow {
        let code = match key.code {
            KeyCode::Char(ch) => KeyCode::Char(ch.to_ascii_lowercase()),
            other => other,
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let editing = self.settings.as_ref().is_some_and(Settings::editing);
        let quick_exit = self.config.exit_on_input && self.settings.is_none() && !self.help;
        if quick_exit
            || code == KeyCode::Char('q') && !editing
            || code == KeyCode::Char('c') && ctrl
        {
            return Flow::Quit;
        }

        let before = self.config.clone();
        if self.settings.is_some() {
            self.panel_key(key);
        } else if self.help {
            if !matches!(code, KeyCode::Esc | KeyCode::Char('?')) {
                return Flow::Continue;
            }
            self.help = false;
            self.resume();
        } else if !self.command(key, code) {
            return Flow::Continue;
        }

        if before.scene != self.config.scene {
            self.cycling.enter();
        }
        if before.ascii != self.config.ascii {
            self.color_mode = ColorMode::detect(self.config.ascii);
            self.recolor();
        }
        if before.fps != self.config.fps {
            let now = Instant::now();
            self.pacing = Pacing::new(self.config.fps, now);
            self.next = now;
        }
        if before.stage() != self.config.stage() {
            self.leave(before);
        }
        self.capture.configure(&self.config, self.playing());
        if !self.config.mouse {
            self.pointer = None;
        }
        self.dirty = true;
        Flow::Continue
    }

    fn panel_key(&mut self, key: KeyEvent) {
        let Some(panel) = &mut self.settings else {
            return;
        };
        match panel.key(&mut self.config, key) {
            SettingsAction::Continue => {}
            SettingsAction::RetryAudio => {
                self.capture.retry(&self.config);
                panel.message = Some("Audio setup / retry. Ctrl+S to keep this preference".into());
            }
            SettingsAction::Cancel => {
                self.config = self.settings.take().expect("settings panel").cancel();
                self.notice.set("Settings cancelled");
            }
            SettingsAction::Save => {
                let merged = panel.merged(&self.config, &self.saved);
                match self.store.save(&merged) {
                    Ok(()) => {
                        self.saved = merged;
                        self.settings = None;
                        self.notice.set("Settings saved");
                    }
                    Err(error) => {
                        panel.message = Some(format!("Save failed: {error}"));
                        panel.preview = false;
                    }
                }
            }
        }
    }

    /// Keys that act on the picture itself. False when the key means nothing.
    fn command(&mut self, key: KeyEvent, code: KeyCode) -> bool {
        let config = &mut self.config;
        match code {
            KeyCode::Left => config.scene = step(config.scene, -1),
            KeyCode::Right => config.scene = step(config.scene, 1),
            KeyCode::Up | KeyCode::Down => {
                config.intensity = if code == KeyCode::Up {
                    config.intensity.saturating_add(5).min(100)
                } else {
                    config.intensity.saturating_sub(5)
                };
                self.notice
                    .print(format_args!("Intensity {}%", config.intensity));
            }
            KeyCode::Char('c') => {
                config.theme = config.theme.cycle(1, config.extended_palettes);
                self.notice
                    .print(format_args!("{} palette", config.theme.name()));
            }
            KeyCode::Char('a') => {
                config.audio = !config.audio;
                self.notice.set(if config.audio {
                    "System audio on"
                } else {
                    "System audio off"
                });
            }
            KeyCode::Char('m') => {
                self.notice.set(if self.capture.toggle_simulation() {
                    "Simulated music on"
                } else {
                    "Simulated music off"
                });
            }
            KeyCode::Char('v') => {
                let back =
                    key.modifiers.contains(KeyModifiers::SHIFT) || key.code == KeyCode::Char('V');
                if let Some(name) = self.cycling.manual(config, if back { -1 } else { 1 }) {
                    self.notice.set(name);
                }
            }
            KeyCode::Char('r') => {
                let skip = 1 + (self.rng.next() % (Mode::COUNT - 1)) as isize;
                config.scene = step(config.scene, skip);
            }
            KeyCode::Char('t') => config.identity.visible = !config.identity.visible,
            KeyCode::Char('h') => config.hud = !config.hud,
            KeyCode::Char('f') => {
                config.fps = step(config.fps, 1);
                if config.fps == FrameRate::Adaptive {
                    self.notice.set("Adaptive frame rate");
                } else {
                    self.notice.print(format_args!("{} FPS", config.fps.fps()));
                }
            }
            KeyCode::Char('s') => {
                let mut panel = Settings::new(config);
                panel.message.clone_from(&self.store.warning);
                self.settings = Some(panel);
                self.cut = Cut::Done;
            }
            KeyCode::Char(' ') => {
                self.paused = !self.paused;
                self.resume();
            }
            KeyCode::Char('?') => self.help = true,
            _ => return false,
        }
        true
    }
}

/// The optional line of status text in the corner.
struct Hud {
    text: String,
    key: Option<(&'static str, u32, &'static str, bool, bool)>,
    since: Instant,
    completed: u64,
    rate: u32,
}

impl Hud {
    fn new(now: Instant) -> Self {
        Self {
            text: String::with_capacity(96),
            key: None,
            since: now,
            completed: 0,
            rate: 0,
        }
    }

    fn draw(
        &mut self,
        frame: &mut Frame,
        config: &Config,
        status: &'static str,
        paused: bool,
        now: Instant,
        renderer: &Renderer,
    ) {
        let elapsed = now.saturating_duration_since(self.since);
        if elapsed >= Duration::from_secs(1) {
            let drawn = renderer.stats.completed - self.completed;
            self.rate = (drawn as f64 / elapsed.as_secs_f64()).round() as u32;
            self.since = now;
            self.completed = renderer.stats.completed;
        }
        if !(config.hud || config.show_fps || paused) {
            return;
        }
        let scene = config.scene.name();
        let rate = if paused { 0 } else { self.rate };
        let key = (scene, rate, status, config.hud, config.show_fps);
        if self.key != Some(key) {
            self.key = Some(key);
            self.text.clear();
            if config.hud || paused {
                let _ = write!(self.text, "{scene}  /  {status}");
            }
            if config.show_fps {
                if !self.text.is_empty() {
                    self.text.push_str("  /  ");
                }
                let _ = write!(self.text, "{rate} draws/s");
            }
        }
        frame.text(
            1,
            frame.h - 1,
            &self.text,
            frame.w - 2,
            shade(4, 0.75),
            config.ascii,
        );
    }
}

struct Notice {
    text: String,
    until: Instant,
}

impl Notice {
    fn new(now: Instant, initial: Option<&str>) -> Self {
        Self {
            text: initial.unwrap_or("").into(),
            until: now + Duration::from_secs(4),
        }
    }

    fn print(&mut self, message: std::fmt::Arguments<'_>) {
        self.text.clear();
        let _ = self.text.write_fmt(message);
        self.until = Instant::now() + Duration::from_millis(1700);
    }

    fn set(&mut self, message: &str) {
        self.print(format_args!("{message}"));
    }

    fn expire(&mut self, now: Instant) -> bool {
        if !self.text.is_empty() && now >= self.until {
            self.text.clear();
            true
        } else {
            false
        }
    }

    fn draw(&self, frame: &mut Frame, config: &Config, paused: bool) {
        if !self.text.is_empty() {
            let y = frame.h - 1 - i32::from(config.hud || config.show_fps || paused);
            frame.text(1, y, &self.text, frame.w - 2, shade(0, 0.76), config.ascii);
        }
    }
}

struct Pacing {
    mode: FrameRate,
    target: u32,
    measured: u32,
    since: Instant,
    frames: u32,
    slow: u32,
    work: Duration,
    pressure: u8,
    spare: u8,
}
impl Pacing {
    fn new(mode: FrameRate, now: Instant) -> Self {
        let target = mode.fps();
        Self {
            mode,
            target,
            measured: target,
            since: now,
            frames: 0,
            slow: 0,
            work: Duration::ZERO,
            pressure: 0,
            spare: 0,
        }
    }

    fn period(&self) -> Duration {
        Duration::from_nanos(1_000_000_000 / u64::from(self.target))
    }

    fn restart(&mut self, now: Instant) {
        self.since = now;
        self.frames = 0;
        self.slow = 0;
        self.work = Duration::ZERO;
    }

    #[cfg(test)]
    fn frame(&mut self, now: Instant, work: Duration) -> bool {
        self.observe(now, work, false)
    }

    fn observe(&mut self, now: Instant, work: Duration, congested: bool) -> bool {
        self.frames += 1;
        self.slow += u32::from(congested || work > self.period().mul_f32(0.89));
        self.work += work;
        let window = now.saturating_duration_since(self.since);
        if window < Duration::from_secs(1) {
            return false;
        }
        self.measured = (self.frames as f32 / window.as_secs_f32()).round() as u32;
        let before = self.target;
        if self.mode == FrameRate::Adaptive {
            let expected = self.target;
            let crowded = self.measured * 100 < expected * 82 || self.slow * 5 >= self.frames;
            let spare = self.target < 60
                && self.measured * 100 >= expected * 94
                && self.work.as_secs_f32() / (self.frames as f32)
                    < self.period().as_secs_f32() * 0.25;
            self.pressure = if crowded { self.pressure + 1 } else { 0 };
            self.spare = if spare { self.spare + 1 } else { 0 };
            if self.pressure >= 3 {
                self.target = (self.target / 2).max(15);
                self.pressure = 0;
                self.spare = 0;
            } else if self.spare >= 9 {
                self.target = (self.target * 2).min(60);
                self.pressure = 0;
                self.spare = 0;
            }
        }
        self.restart(now);
        self.target != before
    }
}

fn draw_help(frame: &mut Frame, ascii: bool) {
    let lines = [
        "NULL / CONTROLS",
        "",
        "Left / Right   Change scene",
        "Up / Down      Intensity",
        "C  Palette     A  System audio",
        "M  Simulated music fallback",
        "R  Random      T  Identity",
        "H  HUD         F  Frame rate",
        "S  Settings    Space Pause",
        "V / Shift+V    Next / previous variant",
        "Esc            Close help",
        "Q / Ctrl+C     Quit",
    ];
    let w = frame.w.min(43);
    let h = frame.h.min(lines.len() as i32 + 4);
    let x = (frame.w - w) / 2;
    let y = (frame.h - h) / 2;
    frame.erase(x, y, w, h);
    let pad = i32::from(w > 5) * 2;
    for (i, line) in lines.iter().take((h - pad).max(0) as usize).enumerate() {
        frame.text(
            x + pad,
            y + pad + i as i32,
            line,
            w - pad,
            shade(if i == 0 { 0 } else { 4 }, 0.9),
            ascii,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_rate_responds_to_sustained_load_and_recovers_slowly() {
        let start = Instant::now();
        let mut pacing = Pacing::new(FrameRate::Adaptive, start);
        for frame in 1..=110 {
            pacing.frame(
                start + Duration::from_millis(frame * 30),
                Duration::from_millis(18),
            );
        }
        assert_eq!(pacing.target, 30);
        for frame in 111..=315 {
            pacing.frame(
                start + Duration::from_millis(frame * 30),
                Duration::from_millis(1),
            );
        }
        assert_eq!(pacing.target, 30);
        for frame in 316..=465 {
            pacing.frame(
                start + Duration::from_millis(frame * 30),
                Duration::from_millis(1),
            );
        }
        assert_eq!(pacing.target, 60);
    }
}
