//! An offline bench for looking at scenes. It plays them at 60 frames a second
//! with scripted music, pointer and clicks, saves stills, and estimates what
//! the frames would cost a terminal. See scripts/stills.py.

use std::{fs, path::Path, time::Instant};

use clap::Parser;

use crate::{
    audio::{Signal, simulated_signal},
    config::{Cli, Config},
    identity::Typography,
    information::Information,
    scene::{Look, SceneFrame, Scenes},
    terminal::{Frame, Renderer},
    theme::{ColorMode, Colors, INK, VOID},
};

const FPS: usize = 60;

/// `name | arguments | grid | stills at seconds | quiet or music | pointer | clicks`
struct Case {
    name: String,
    config: Config,
    grid: (u16, u16),
    stills: Vec<f32>,
    music: bool,
    pointer: Pointer,
    clicks: Vec<(f32, f32, f32)>,
}

enum Pointer {
    Away,
    Held(f32, f32),
    Sweep,
}

impl Case {
    fn parse(line: &str) -> Self {
        let mut parts = line.split('|').map(str::trim);
        let mut next = || parts.next().unwrap_or("");
        let name = next().to_owned();
        let arguments = next();
        let cli = Cli::try_parse_from(std::iter::once("null").chain(arguments.split_whitespace()))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let numbers = |text: &str| -> Vec<f32> {
            text.split(',')
                .filter_map(|n| n.trim().parse().ok())
                .collect()
        };
        let grid = next();
        let (w, h) = grid.split_once('x').unwrap_or(("150", "40"));
        let stills = numbers(next());
        let music = next() == "music";
        let pointer = match next() {
            "" | "away" => Pointer::Away,
            "sweep" => Pointer::Sweep,
            held => {
                let at = numbers(held);
                Pointer::Held(at[0], at[1])
            }
        };
        let clicks = next().split(';').map(numbers).filter(|c| c.len() == 3);
        Self {
            config: cli.apply(Config::default()),
            grid: (w.parse().unwrap(), h.parse().unwrap()),
            stills,
            music,
            pointer,
            clicks: clicks.map(|c| (c[0], c[1], c[2])).collect(),
            name,
        }
    }

    fn play(&self, out: &Path) -> String {
        let (w, h) = self.grid;
        let scheme = Look::of(&self.config).scheme();
        let colors = Colors::new(&scheme, ColorMode::TrueColor);
        let slots = scheme.slots();
        let mut frame = Frame::new(w, h);
        let mut renderer = Renderer::new(w, h);
        renderer.patient = true;
        let mut scenes = Scenes::new(41);
        let mut title = Typography::default();
        let start = Instant::now();
        let mut info = Information::new(start, None);
        info.update(start, &self.config, false);
        let end = self.stills.iter().copied().fold(0.5, f32::max);
        let frames = (end * FPS as f32) as usize + 1;
        let mut totals = [0; 5];
        let (mut drawn, mut counted, mut thinking, mut slowest) = (0, 0, 0.0, 0.0_f64);
        let mut due = self.stills.iter().copied().enumerate().peekable();
        for tick in 0..frames {
            let time = tick as f32 / FPS as f32;
            let audio = if self.music {
                simulated_signal(time, 0.7)
            } else {
                Signal::default()
            };
            let place =
                |x: f32, y: f32| ((x * f32::from(w - 1)) as i32, (y * f32::from(h - 1)) as i32);
            let click = self
                .clicks
                .iter()
                .find(|(at, ..)| (*at * FPS as f32) as usize == tick)
                .map(|&(_, x, y)| place(x, y));
            let mouse = match self.pointer {
                Pointer::Away => None,
                Pointer::Held(x, y) => Some(place(x, y)),
                Pointer::Sweep => Some(place(
                    0.5 + 0.35 * (time * 1.8).sin(),
                    0.5 + 0.35 * (time * 1.5).cos(),
                )),
            };
            let context = SceneFrame {
                dt: if tick == 0 { 0.0 } else { 1.0 / FPS as f32 },
                time,
                config: &self.config,
                audio,
                mouse: mouse.or(click),
                click,
            };
            let begun = Instant::now();
            frame.clear();
            scenes.draw(&mut frame, &context);
            title.draw(&mut frame, &context);
            info.draw(&mut frame, &self.config, start);
            let spent = begun.elapsed().as_secs_f64() * 1e3;
            let cost = renderer.probe(&frame, &colors);
            if tick >= FPS / 2 {
                counted += 1;
                drawn += usize::from(cost[0] > 0);
                thinking += spent;
                slowest = slowest.max(spent);
                for (total, value) in totals.iter_mut().zip(cost) {
                    *total += value;
                }
            }
            while let Some(&(index, at)) = due.peek()
                && time + 0.5 / FPS as f32 >= at
            {
                due.next();
                let mut bytes = Vec::with_capacity(usize::from(w) * usize::from(h) * 10 + 4);
                bytes.extend(w.to_le_bytes());
                bytes.extend(h.to_le_bytes());
                for y in 0..i32::from(h) {
                    for x in 0..i32::from(w) {
                        let cell = frame.cell(x, y).unwrap();
                        bytes.extend(u32::from(cell.glyph).to_le_bytes());
                        for slot in [cell.ink, cell.paper] {
                            let slot = if slot == VOID { INK } else { slot };
                            let (r, g, b) = slots[usize::from(slot)];
                            bytes.extend([r, g, b]);
                        }
                    }
                }
                fs::write(out.join(format!("{}-{index}.cells", self.name)), bytes).unwrap();
            }
        }
        if std::env::var_os("NULL_LAB_ROWS").is_some() {
            fs::write(out.join("rows.txt"), format!("{:?}", renderer.runs())).unwrap();
        }
        let per = |value: usize| value as f64 / counted.max(1) as f64;
        let [bytes, rows, runs, painted, glyphs] = totals;
        // Work for Terminal.app, fitted to measured repaints of known content.
        let traffic = per(bytes) * FPS as f64 / 1024.0;
        let work = per(drawn) * 307.0 + traffic * 1.03 + per(painted) * 2.46 + per(glyphs) * 0.16;
        // The system moves heavier loads to cores that need far more power.
        let known = [
            (0.0, 2.0),
            (800.0, 40.0),
            (1_200.0, 63.0),
            (1_550.0, 88.0),
            (1_850.0, 135.0),
            (2_100.0, 200.0),
            (2_400.0, 265.0),
            (2_700.0, 375.0),
            (4_200.0, 1_000.0),
            (9_400.0, 2_400.0),
        ];
        let next = known
            .iter()
            .position(|(at, _)| *at > work)
            .unwrap_or(known.len() - 1)
            .max(1);
        let ((a, low), (b, high)) = (known[next - 1], known[next]);
        let estimate = low + (high - low) * (work - a) / (b - a);
        format!(
            "{:20} {:4.1} draws/s {:6.1} KiB/s  span {:4.1}  runs {:5.0}  painted {:5.0}  glyphs {:5.0}  {:5.0} M/s ~{:5.0} mW  {:5.2} ms (max {:5.2})",
            self.name,
            per(drawn) * FPS as f64,
            per(bytes) * FPS as f64 / 1024.0,
            per(rows),
            per(runs),
            per(painted),
            per(glyphs),
            work,
            estimate,
            thinking / counted.max(1) as f64,
            slowest,
        )
    }
}

#[test]
#[ignore = "driven by scripts/stills.py"]
fn play() {
    let out = std::env::var("NULL_LAB_OUT").expect("NULL_LAB_OUT names a folder");
    let cases = std::env::var("NULL_LAB_CASES").expect("NULL_LAB_CASES lists the cases");
    let cases: Vec<_> = cases
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(Case::parse)
        .collect();
    let results: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = cases
            .iter()
            .map(|case| scope.spawn(|| case.play(Path::new(&out))))
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect()
    });
    fs::write(
        Path::new(&out).join("summary.txt"),
        results.join("\n") + "\n",
    )
    .unwrap();
}
