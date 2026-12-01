use std::{
    fmt::Write as _,
    io,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind},
    terminal,
};

use crate::{
    audio::Audio,
    config::{Cli, Config, FrameRate, Mode, Palette, Store, step},
    identity::Typography,
    metrics::FrameReport,
    scene::{Rng, SceneFrame, Scenes},
    settings::{Settings, SettingsAction},
    terminal::{Frame, Renderer, Terminal, viewport_origin},
    theme::{ColorMode, Colors, shade},
};

const TRANSITION_SECONDS: f32 = 0.26;

pub fn run(cli: &Cli, mut store: Store, mut saved: Config) -> io::Result<()> {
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
    let shutdown = {
        use std::sync::{Arc, atomic::AtomicBool};
        let flag = Arc::new(AtomicBool::new(false));
        for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            signal_hook::flag::register(signal, Arc::clone(&flag))?;
        }
        flag
    };

    // Restore the terminal first on early returns and during panic unwinding.
    let mut capture = Audio::new(seed);
    let mut screen = Terminal::enter()?;
    screen.mouse(config.mouse || config.exit_on_input);
    // Subscribe before sizing so an immediate resize cannot be missed.
    event::poll(Duration::ZERO)?;
    let (mut w, mut h) = terminal::size()?;
    let mut frame = Frame::new(w, h);
    let mut outgoing = Frame::new(w, h);
    let mut renderer = Renderer::new(w, h);
    let mut color_mode = ColorMode::detect(config.ascii);
    let mut palette = scene_palette(&config);
    let mut colors = Colors::new(palette.0, color_mode, palette.1, palette.2);
    let mut scenes = Scenes::new(seed);
    let mut typography = Typography::default();
    capture.configure(&config, true);

    let mut mouse = None;
    let mut pointer_at = Instant::now();
    let mut time = 0.0;
    let mut transition = 1.0_f32;
    let mut cycling = crate::cycle::Cycle::default();
    let mut paused = false;
    let mut help = false;
    let mut settings = cli.settings.then(|| {
        let mut panel = Settings::new(&config);
        panel.message.clone_from(&store.warning);
        panel
    });
    let mut dirty = true;
    let mut last = Instant::now();
    let mut next = last;
    let mut info = crate::information::Information::new(last, store.path.as_deref());
    let mut hud = String::with_capacity(96);
    let mut hud_key = None;
    let mut draw_sample = (last, 0_u64, 0_u32);
    let mut pacing = Pacing::new(config.fps, last);
    let mut notice = Notice::new(last, store.warning.as_deref());
    let mut report = FrameReport::from_env();
    let mut resizing = None;
    let mut queued = false;

    loop {
        #[cfg(unix)]
        if shutdown.load(std::sync::atomic::Ordering::Relaxed) || crate::terminal::input_closed() {
            break;
        }
        let now = Instant::now();
        if let Some((width, height, due)) = resizing
            && now >= due
        {
            resizing = None;
            if (w, h) != (width, height) {
                (w, h) = (width, height);
                frame.resize(w, h);
                outgoing.resize(w, h);
                renderer.resize(w, h);
                queued = false;
                let mode = ColorMode::detect(config.ascii);
                if mode != color_mode {
                    color_mode = mode;
                    palette = scene_palette(&config);
                    colors = Colors::new(palette.0, color_mode, palette.1, palette.2);
                }
            }
            transition = 1.0;
            dirty = true;
        }
        let playing = !paused && !help;
        let opted_in =
            saved.weather && config.weather && saved.weather_location == config.weather_location;
        if info.update(now, &config, opted_in) && !playing {
            dirty = true;
        }
        if notice.expire(now) && !playing {
            dirty = true;
        }
        // Compose against wall time. While VT bytes drain, keep only the latest
        // composed state. The in-flight sequence remains intact across resize.
        let ready = renderer.ready(&screen, now)?;
        if let Some(report) = &mut report {
            report.completed(renderer.stats);
        }
        if resizing.is_none() && (dirty || (playing && now >= next)) {
            let scheduled = playing && now >= next;
            let coalesced = queued;
            let period = pacing.period();
            let missed = if scheduled {
                now.duration_since(next).as_nanos() / period.as_nanos()
            } else {
                0
            };
            let missed = missed.min(u128::from(u32::MAX)) as u32;
            let logical = next + period * missed;
            let elapsed = if scheduled {
                let elapsed = logical.saturating_duration_since(last).as_secs_f32();
                last = logical;
                elapsed
            } else {
                0.0
            };
            let dt = elapsed.min(0.2);
            if scheduled {
                time = (time + elapsed).min(32_768.0);
                // Preserve fractional precision across long sessions.
                if time >= 32_768.0 {
                    time = 0.0;
                }
                if settings.is_none() {
                    let locked = cli.variant_locked(config.scene);
                    if cycling.tick(&mut config, elapsed.min(0.5), locked) {
                        outgoing.copy_from(&frame);
                        transition = 0.0;
                    }
                }
            }
            let selected = scene_palette(&config);
            if selected != palette {
                palette = selected;
                colors = Colors::new(palette.0, color_mode, palette.1, palette.2);
                renderer.invalidate();
            }
            frame.clear();
            let (audio, audio_status) = capture.sample(dt, config.sensitivity);
            let active_pointer = (now.saturating_duration_since(pointer_at)
                < Duration::from_secs(2))
            .then_some(mouse)
            .flatten();
            let context = SceneFrame {
                dt,
                time,
                config: &config,
                audio,
                mouse: active_pointer,
            };
            scenes.draw(&mut frame, &context);
            typography.draw(&mut frame, config.scene, &config, time, audio);
            info.draw(&mut frame, &config, now);
            frame.transition(&outgoing, transition);
            transition = (transition + dt / TRANSITION_SECONDS).min(1.0);
            let elapsed = now.saturating_duration_since(draw_sample.0);
            if elapsed >= Duration::from_secs(1) {
                let transferred = renderer.stats.completed - draw_sample.1;
                draw_sample = (
                    now,
                    renderer.stats.completed,
                    (transferred as f64 / elapsed.as_secs_f64()).round() as u32,
                );
            }
            if config.hud || config.show_fps || paused {
                let label = config.scene.name();
                let audio = if paused { "PAUSED" } else { audio_status };
                let draws = if paused { 0 } else { draw_sample.2 };
                let key = (label, draws, audio, config.hud, config.show_fps);
                if hud_key != Some(key) {
                    hud_key = Some(key);
                    hud.clear();
                    if config.hud || paused {
                        let _ = write!(hud, "{label}  /  {audio}");
                    }
                    if config.show_fps {
                        if !hud.is_empty() {
                            hud.push_str("  /  ");
                        }
                        let _ = write!(hud, "{draws} draws/s");
                    }
                }
                frame.text(
                    1,
                    frame.h - 1,
                    &hud,
                    frame.w - 2,
                    shade(4, 0.75),
                    config.ascii,
                );
            }
            if !notice.text.is_empty() {
                let y = frame.h - 1 - i32::from(config.hud || config.show_fps || paused);
                frame.text(
                    1,
                    y,
                    &notice.text,
                    frame.w - 2,
                    shade(0, 0.76),
                    config.ascii,
                );
            }
            if help {
                draw_help(&mut frame, config.ascii);
            }
            if let Some(panel) = &mut settings {
                panel.draw(&mut frame, &config, capture.backend_status());
            }
            queued = true;
            if scheduled {
                let work = now.elapsed();
                if let Some(report) = &mut report {
                    report.generated(now, work, coalesced, missed, renderer.stats);
                    report.activity(audio.presence, active_pointer.is_some());
                }
                let adapted = pacing.observe(now, work, coalesced);
                next = if adapted {
                    now + pacing.period()
                } else {
                    logical + period
                };
            }
            dirty = false;
        }
        if queued && ready && resizing.is_none() {
            let bytes = renderer.draw(&mut screen, &frame, &colors, now)?;
            if let Some(report) = &mut report {
                report.completed(renderer.stats);
                if bytes == 0 {
                    report.unchanged();
                }
            }
            queued = false;
        }

        let draw = if dirty {
            now
        } else if playing {
            next
        } else {
            now + Duration::from_secs(30)
        };
        let mut deadline = renderer.deadline(draw);
        if let Some(due) = info.deadline(&config) {
            deadline = deadline.min(due);
        }
        if !notice.text.is_empty() {
            deadline = deadline.min(notice.until);
        }
        if let Some((_, _, due)) = resizing {
            deadline = renderer.deadline(due);
        }
        let wait = deadline.saturating_duration_since(Instant::now());
        #[cfg(unix)]
        let wait = wait.min(Duration::from_millis(250));
        if !event::poll(wait)? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                let code = match key.code {
                    KeyCode::Char(ch) => KeyCode::Char(ch.to_ascii_lowercase()),
                    other => other,
                };
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let editing = settings.as_ref().is_some_and(Settings::editing);
                let quick_exit = config.exit_on_input && settings.is_none() && !help;
                if quick_exit
                    || code == KeyCode::Char('q') && !editing
                    || code == KeyCode::Char('c') && ctrl
                {
                    break;
                }

                let old = View::from(&config);
                if let Some(panel) = &mut settings {
                    match panel.key(&mut config, key) {
                        SettingsAction::Continue => {}
                        SettingsAction::RetryAudio => {
                            capture.retry(&config);
                            panel.message =
                                Some("Audio setup / retry. Ctrl+S to keep this preference".into());
                        }
                        SettingsAction::Cancel => {
                            config = settings.take().expect("settings panel").cancel();
                            notice.set("Settings cancelled");
                        }
                        SettingsAction::Save => {
                            let merged = panel.merged(&config, &saved);
                            match store.save(&merged) {
                                Ok(()) => {
                                    saved = merged;
                                    settings = None;
                                    notice.set("Settings saved");
                                }
                                Err(error) => {
                                    panel.message = Some(format!("Save failed: {error}"));
                                    panel.preview = false;
                                }
                            }
                        }
                    }
                } else if help {
                    if matches!(code, KeyCode::Esc | KeyCode::Char('?')) {
                        help = false;
                        last = Instant::now();
                        next = last;
                        pacing.restart(last);
                    } else {
                        continue;
                    }
                } else {
                    match code {
                        KeyCode::Left => config.scene = step(config.scene, -1),
                        KeyCode::Right => config.scene = step(config.scene, 1),
                        KeyCode::Up | KeyCode::Down => {
                            config.intensity = if code == KeyCode::Up {
                                config.intensity.saturating_add(5).min(100)
                            } else {
                                config.intensity.saturating_sub(5)
                            };
                            notice.print(format_args!("Intensity {}%", config.intensity));
                        }
                        KeyCode::Char('c') => {
                            config.theme = config.theme.cycle(1, config.extended_palettes);
                            notice.print(format_args!("{} palette", config.theme.name()));
                        }
                        KeyCode::Char('a') => {
                            config.audio = !config.audio;
                            notice.set(if config.audio {
                                "System audio on"
                            } else {
                                "System audio off"
                            });
                        }
                        KeyCode::Char('m') => {
                            notice.set(if capture.toggle_simulation() {
                                "Simulated music on"
                            } else {
                                "Simulated music off"
                            });
                        }
                        KeyCode::Char('v') => {
                            let previous = key.modifiers.contains(KeyModifiers::SHIFT)
                                || key.code == KeyCode::Char('V');
                            if let Some(name) =
                                cycling.manual(&mut config, if previous { -1 } else { 1 })
                            {
                                outgoing.copy_from(&frame);
                                transition = 0.0;
                                notice.set(name);
                            }
                        }
                        KeyCode::Char('r') => {
                            config.scene =
                                step(config.scene, 1 + (rng.next() % (Mode::COUNT - 1)) as isize)
                        }
                        KeyCode::Char('t') => config.identity.visible = !config.identity.visible,
                        KeyCode::Char('h') => config.hud = !config.hud,
                        KeyCode::Char('f') => {
                            config.fps = step(config.fps, 1);
                            if config.fps == FrameRate::Adaptive {
                                notice.set("Adaptive frame rate");
                            } else {
                                notice.print(format_args!("{} FPS", config.fps.fps()));
                            }
                        }
                        KeyCode::Char('s') => {
                            let mut panel = Settings::new(&config);
                            panel.message.clone_from(&store.warning);
                            settings = Some(panel);
                            transition = 1.0;
                        }
                        KeyCode::Char(' ') => {
                            paused = !paused;
                            last = Instant::now();
                            next = last;
                            pacing.restart(last);
                        }
                        KeyCode::Char('?') => help = true,
                        _ => continue,
                    }
                }

                if old.scene != config.scene {
                    cycling.enter();
                    if paused
                        || settings.is_some()
                        || old.theme != config.theme
                        || old.ascii != config.ascii
                    {
                        transition = 1.0;
                    } else {
                        outgoing.copy_from(&frame);
                        transition = 0.0;
                    }
                }
                if old.theme != config.theme || old.ascii != config.ascii {
                    color_mode = ColorMode::detect(config.ascii);
                    palette = scene_palette(&config);
                    colors = Colors::new(palette.0, color_mode, palette.1, palette.2);
                    renderer.invalidate();
                    transition = 1.0;
                }
                if old.fps != config.fps {
                    let now = Instant::now();
                    pacing = Pacing::new(config.fps, now);
                    next = now;
                }
                capture.configure(&config, !paused && !help);
                screen.mouse(config.mouse || config.exit_on_input && settings.is_none());
                if !config.mouse {
                    mouse = None;
                }
                dirty = true;
            }
            Event::Paste(text) => {
                if let Some(panel) = &mut settings {
                    panel.paste(&mut config, &text);
                    dirty = panel.editing();
                } else if config.exit_on_input && !help {
                    break;
                }
            }
            Event::Mouse(event) => {
                if config.exit_on_input
                    && settings.is_none()
                    && !help
                    && !matches!(event.kind, MouseEventKind::Up(_))
                {
                    break;
                }
                if config.mouse && resizing.is_none() {
                    let origin = viewport_origin(w, h);
                    let x = i32::from(event.column) - i32::from(origin.0);
                    let y = i32::from(event.row) - i32::from(origin.1);
                    pointer_at = now;
                    mouse =
                        ((0..frame.w).contains(&x) && (0..frame.h).contains(&y)).then_some((x, y));
                }
            }
            Event::Resize(width, height) if (width, height) != (w, h) || resizing.is_some() => {
                resizing = Some((width, height, Instant::now() + Duration::from_millis(45)));
                mouse = None;
            }
            _ => {}
        }
    }
    drop(screen);
    drop(capture);
    if let Some(report) = report {
        report.write(renderer.stats)?;
    }
    Ok(())
}

fn scene_palette(config: &Config) -> (Palette, Option<Mode>, Option<Palette>) {
    let (palette, scene) = match (config.theme, config.scene) {
        (Palette::Acid, Mode::Inferno) => (Palette::Amber, None),
        (Palette::Acid, scene @ (Mode::Orbit | Mode::Galaxy | Mode::Singularity)) => {
            (Palette::Acid, Some(scene))
        }
        (
            Palette::Mocha
            | Palette::MochaDark
            | Palette::Macchiato
            | Palette::Frappe
            | Palette::Latte
            | Palette::Ember
            | Palette::Glacier,
            scene,
        ) => (config.theme, Some(scene)),
        _ => (config.theme, None),
    };
    let accents = if config.scene == Mode::Spectrum {
        crate::theme::spectrum_accents(config.spectrum_color, config.spectrum_palette)
    } else {
        None
    };
    (palette, scene, accents)
}

struct View {
    scene: Mode,
    theme: crate::config::Palette,
    ascii: bool,
    fps: FrameRate,
}

impl From<&Config> for View {
    fn from(config: &Config) -> Self {
        Self {
            scene: config.scene,
            theme: config.theme,
            ascii: config.ascii,
            fps: config.fps,
        }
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
