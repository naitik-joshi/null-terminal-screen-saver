use std::{
    io,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use chrono::Local;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind},
    terminal,
};

use crate::{
    audio::Audio,
    config::{Cli, Config, step},
    identity::Typography,
    scene::{Rng, SceneFrame, Scenes},
    terminal::{Frame, Renderer, Terminal},
    theme::{ColorMode, Colors, shade},
};

pub fn run(cli: &Cli, mut config: Config) -> io::Result<()> {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let mut rng = Rng::new(seed);
    if cli.shuffle || (config.shuffle && !cli.has_scene()) {
        config.scene = step(config.scene, (rng.next() % 6) as isize);
    }
    let mut screen = Terminal::enter()?;
    screen.mouse(config.mouse || config.exit_on_input);
    let (w, h) = terminal::size()?;
    let mut frame = Frame::new(w, h);
    let mut outgoing = Frame::new(w, h);
    let mut renderer = Renderer::new(w, h);
    let mut colors = Colors::new(config.theme, ColorMode::detect(config.ascii));
    let mut scenes = Scenes::new(seed);
    let mut typography = Typography::default();
    let mut capture = Audio::default();
    capture.configure(&config);

    let mut mouse = None;
    let mut time = 0.0;
    let mut transition = 1.0_f32;
    let mut since_scene = 0.0;
    let mut paused = false;
    let mut help = false;
    let mut dirty = true;
    let mut last = Instant::now();
    let mut next = last;
    let mut clock_due = last;
    let mut time_text = String::new();
    let mut date_text = String::new();

    'main: loop {
        let now = Instant::now();
        let playing = !paused && !help;
        let show_time =
            config.hud && config.clock || config.identity.visible && config.identity.date;
        if show_time && now >= clock_due {
            let local = Local::now();
            time_text = local.format("%H:%M:%S").to_string();
            date_text = local.format("%Y-%m-%d").to_string();
            clock_due = now + Duration::from_secs(1);
            dirty = true;
        }
        if dirty || (playing && now >= next) {
            let dt = if playing {
                now.saturating_duration_since(last).as_secs_f32().min(0.1)
            } else {
                0.0
            };
            last = now;
            if playing {
                time += dt;
                since_scene += dt;
                if config.cycle && since_scene >= f32::from(config.cycle_seconds) {
                    outgoing.copy_from(&frame);
                    transition = 0.0;
                    config.scene = step(config.scene, 1);
                    since_scene = 0.0;
                }
            }
            frame.clear();
            let (audio, audio_status) = capture.sample(dt, config.sensitivity);
            let context = SceneFrame {
                dt,
                time,
                config: &config,
                audio,
                mouse,
            };
            scenes.draw(&mut frame, &context);
            typography.draw(
                &mut frame,
                config.scene,
                &config,
                time,
                audio.energy,
                &date_text,
            );
            frame.transition(&outgoing, transition);
            transition = (transition + dt * 3.8).min(1.0);
            if config.hud || paused {
                let label = config.scene.name();
                let footer = format!(
                    "{label}  /  {} FPS  /  {}  {}",
                    config.fps.fps(),
                    if paused { "PAUSED" } else { audio_status },
                    if config.hud && config.clock {
                        &time_text
                    } else {
                        ""
                    }
                );
                frame.text(
                    1,
                    frame.h - 1,
                    &footer,
                    frame.w - 2,
                    shade(4, 0.75),
                    config.ascii,
                );
            }
            if help {
                draw_help(&mut frame, config.ascii);
            }
            renderer.draw(&mut screen, &frame, &colors)?;
            let period = Duration::from_secs_f64(1.0 / f64::from(config.fps.fps()));
            next = if now.saturating_duration_since(next) > period {
                now + period
            } else {
                next + period
            };
            dirty = false;
        }

        let wait = if playing {
            next
        } else if show_time {
            clock_due
        } else {
            Instant::now() + Duration::from_secs(30)
        };
        if !event::poll(wait.saturating_duration_since(Instant::now()))? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                let code = match key.code {
                    KeyCode::Char(ch) => KeyCode::Char(ch.to_ascii_lowercase()),
                    other => other,
                };
                if config.exit_on_input
                    || code == KeyCode::Char('q')
                    || (code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
                {
                    break 'main;
                }
                if help {
                    if matches!(code, KeyCode::Esc | KeyCode::Char('?')) {
                        help = false;
                        last = Instant::now();
                        next = last;
                        dirty = true;
                    }
                    continue;
                }
                let old = config.scene;
                match code {
                    KeyCode::Left => config.scene = step(old, -1),
                    KeyCode::Right => config.scene = step(old, 1),
                    KeyCode::Up => config.intensity = config.intensity.saturating_add(5).min(100),
                    KeyCode::Down => config.intensity = config.intensity.saturating_sub(5),
                    KeyCode::Char('c') => {
                        config.theme = step(config.theme, 1);
                        colors = Colors::new(config.theme, ColorMode::detect(config.ascii));
                        renderer.invalidate();
                        transition = 1.0;
                    }
                    KeyCode::Char('a') => {
                        config.audio = !config.audio;
                        capture.configure(&config);
                    }
                    KeyCode::Char('r') => config.scene = step(old, 1 + (rng.next() % 5) as isize),
                    KeyCode::Char('t') => config.identity.visible = !config.identity.visible,
                    KeyCode::Char('h') => config.hud = !config.hud,
                    KeyCode::Char('f') => {
                        config.fps = step(config.fps, 1);
                        next = Instant::now();
                    }
                    KeyCode::Char(' ') => {
                        paused = !paused;
                        last = Instant::now();
                        next = last;
                    }
                    KeyCode::Char('?') => help = true,
                    _ => continue,
                }
                if old != config.scene {
                    outgoing.copy_from(&frame);
                    transition = if paused { 1.0 } else { 0.0 };
                    since_scene = 0.0;
                }
                dirty = true;
            }
            Event::Mouse(event) => {
                if config.exit_on_input && !matches!(event.kind, MouseEventKind::Up(_)) {
                    break 'main;
                }
                if config.mouse {
                    mouse = Some((i32::from(event.column), i32::from(event.row)));
                }
            }
            Event::Resize(w, h) => {
                frame.resize(w, h);
                outgoing.resize(w, h);
                renderer.resize(w, h);
                transition = 1.0;
                dirty = true;
            }
            _ => {}
        }
    }
    Ok(())
}

fn draw_help(frame: &mut Frame, ascii: bool) {
    let lines = [
        "NULL / CONTROLS",
        "",
        "Left / Right   Change scene",
        "Up / Down      Intensity",
        "C  Palette     A  Audio",
        "R  Random      T  Identity",
        "H  HUD         F  Frame rate",
        "Space          Pause",
        "Esc            Close help",
        "Q / Ctrl+C     Quit",
    ];
    let w = frame.w.min(36);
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
