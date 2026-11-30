use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::config::WeatherUnit;

const REFRESH: Duration = Duration::from_secs(45 * 60);
const POLL: Duration = Duration::from_millis(150);
const LIMIT: u64 = 64 * 1024;

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Reading {
    temperature_2m: f32,
    weather_code: u8,
    #[serde(default)]
    fetched: u64,
}

#[derive(Deserialize, Serialize)]
struct Cache {
    location: String,
    reading: Reading,
}

enum Event {
    Reading(Reading),
    Done { success: bool, wait: Duration },
}

struct Task {
    stop: Arc<AtomicBool>,
    updates: Receiver<Event>,
    thread: JoinHandle<()>,
}

pub struct Weather {
    location: Option<String>,
    read: Option<Reading>,
    stale: bool,
    due: Instant,
    poll: Instant,
    cache: Option<PathBuf>,
    task: Option<Task>,
}

impl Weather {
    pub fn new(now: Instant, config: Option<&Path>) -> Self {
        Self {
            location: None,
            read: None,
            stale: false,
            due: now,
            poll: now,
            cache: config.map(|path| path.with_extension("weather.toml")),
            task: None,
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.task
            .as_ref()
            .map(|_| self.poll)
            .or_else(|| self.location.as_ref().map(|_| self.due))
    }

    pub fn update(&mut self, now: Instant, location: Option<&str>) -> bool {
        let location = location.map(str::trim).filter(|text| !text.is_empty());
        let changed = self.location.as_deref() != location;
        if changed {
            if let Some(task) = &self.task {
                task.stop.store(true, Ordering::Relaxed);
            }
            self.location = location.map(str::to_owned);
            self.read = None;
            self.stale = false;
            self.due = now;
        }
        let mut updated = changed;
        if let Some(task) = &self.task {
            let finished = task.thread.is_finished();
            if !task.stop.load(Ordering::Relaxed) {
                for event in task.updates.try_iter() {
                    match event {
                        Event::Reading(reading) => self.read = Some(reading),
                        Event::Done { success, wait } => {
                            self.stale = !success;
                            self.due = now + wait;
                        }
                    }
                    updated = true;
                }
            }
            self.poll = now + POLL;
            if finished {
                let task = self.task.take().expect("finished weather worker");
                let _ = task.thread.join();
            }
        }
        if let Some(location) = &self.location
            && self.task.is_none()
            && now >= self.due
        {
            self.due = now + REFRESH;
            self.poll = now + POLL;
            self.task = start(location.clone(), self.cache.clone());
        }
        updated
    }

    pub fn text(&self, unit: WeatherUnit, ascii: bool, out: &mut String) {
        use std::fmt::Write as _;
        out.clear();
        let Some(value) = self.read else {
            return;
        };
        let (icon, condition) = match value.weather_code {
            0 => ('☀', "Clear"),
            1..=3 => ('☁', "Cloudy"),
            45 | 48 => ('≋', "Fog"),
            51..=57 => ('☂', "Drizzle"),
            61..=67 | 80..=82 => ('☂', "Rain"),
            71..=77 | 85 | 86 => ('❄', "Snow"),
            95..=99 => ('ϟ', "Thunder"),
            _ => ('·', "Weather"),
        };
        let (temp, suffix) = match unit {
            WeatherUnit::Celsius => (value.temperature_2m, "C"),
            WeatherUnit::Fahrenheit => (value.temperature_2m * 1.8 + 32.0, "F"),
        };
        let stale = if self.stale || age(value) >= Duration::from_secs(3600) {
            " (cached)"
        } else {
            ""
        };
        if !ascii && crate::config::safe_char(icon) {
            let _ = write!(out, "{icon} ");
        }
        let degree = if ascii { "" } else { "°" };
        let _ = write!(
            out,
            "{temp:.0}{degree}{suffix}  {condition}{stale} / Open-Meteo"
        );
    }
}

impl Drop for Weather {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.stop.store(true, Ordering::Relaxed);
            let _ = task.thread.join();
        }
    }
}

fn start(location: String, cache: Option<PathBuf>) -> Option<Task> {
    let stop = Arc::new(AtomicBool::new(false));
    let (send, updates) = mpsc::channel();
    let cancelled = Arc::clone(&stop);
    let thread = thread::Builder::new()
        .name("weather".into())
        .spawn(move || run(&location, cache.as_deref(), &cancelled, &send))
        .ok()?;
    Some(Task {
        stop,
        updates,
        thread,
    })
}

fn elapsed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn age(reading: Reading) -> Duration {
    Duration::from_secs(elapsed().saturating_sub(reading.fetched))
}

fn run(location: &str, path: Option<&Path>, stop: &AtomicBool, send: &Sender<Event>) {
    if let Some(cache) = path.and_then(|path| load_cache(path, location)) {
        let _ = send.send(Event::Reading(cache));
        if age(cache) < REFRESH {
            let _ = send.send(Event::Done {
                success: true,
                wait: REFRESH - age(cache).min(REFRESH),
            });
            return;
        }
    }
    let reading = (!stop.load(Ordering::Relaxed))
        .then(|| query(location, stop))
        .flatten();
    if let Some(reading) = reading {
        let _ = send.send(Event::Reading(reading));
        if !stop.load(Ordering::Relaxed)
            && let Some(path) = path
        {
            save_cache(
                path,
                Cache {
                    location: location.to_owned(),
                    reading,
                },
            );
        }
    }
    let _ = send.send(Event::Done {
        success: reading.is_some(),
        wait: REFRESH,
    });
}

fn load_cache(path: &Path, location: &str) -> Option<Reading> {
    let mut text = String::new();
    File::open(path)
        .ok()?
        .take(4096)
        .read_to_string(&mut text)
        .ok()?;
    let cache: Cache = toml::from_str(&text).ok()?;
    (cache.location == location && valid_reading(cache.reading)).then_some(cache.reading)
}

fn save_cache(path: &Path, cache: Cache) {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if fs::create_dir_all(parent).is_ok()
        && let Ok(mut file) = tempfile::NamedTempFile::new_in(parent)
        && let Ok(text) = toml::to_string(&cache)
        && file.write_all(text.as_bytes()).is_ok()
    {
        let _ = file.persist(path);
    }
}

#[derive(Deserialize)]
struct Location {
    latitude: f32,
    longitude: f32,
}

fn coordinates(location: &str) -> Option<Location> {
    let (lat, lon) = location.split_once(',')?;
    let point = Location {
        latitude: lat.trim().parse().ok()?,
        longitude: lon.trim().parse().ok()?,
    };
    valid_location(&point).then_some(point)
}

fn valid_location(point: &Location) -> bool {
    (-90.0..=90.0).contains(&point.latitude) && (-180.0..=180.0).contains(&point.longitude)
}

fn valid_reading(reading: Reading) -> bool {
    (-120.0..=100.0).contains(&reading.temperature_2m)
}

fn query(location: &str, stop: &AtomicBool) -> Option<Reading> {
    #[derive(Deserialize)]
    struct Search {
        results: Vec<Location>,
    }
    #[derive(Deserialize)]
    struct Current {
        current: Reading,
    }

    let point = match coordinates(location) {
        Some(point) => point,
        None => {
            let search = curl_json(
                "https://geocoding-api.open-meteo.com/v1/search",
                &[&format!("name={location}"), "count=1", "language=en"],
                stop,
            )?;
            serde_json::from_slice::<Search>(&search)
                .ok()?
                .results
                .into_iter()
                .find(valid_location)?
        }
    };
    let raw = curl_json(
        "https://api.open-meteo.com/v1/forecast",
        &[
            &format!("latitude={}", point.latitude),
            &format!("longitude={}", point.longitude),
            "current=temperature_2m,weather_code",
        ],
        stop,
    )?;
    let mut reading = serde_json::from_slice::<Current>(&raw).ok()?.current;
    reading.fetched = elapsed();
    valid_reading(reading).then_some(reading)
}

fn curl_json(url: &str, parameters: &[&str], stop: &AtomicBool) -> Option<Vec<u8>> {
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    let mut output = tempfile::tempfile().ok()?;
    let mut command = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command.args([
        "-q",
        "--silent",
        "--fail",
        "--proto",
        "=https",
        "--max-time",
        "4",
        "--connect-timeout",
        "2",
        "--max-filesize",
        "65536",
        "--get",
    ]);
    for parameter in parameters {
        command.args(["--data-urlencode", parameter]);
    }
    let mut child = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(output.try_clone().ok()?)
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let done = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return None,
            Ok(None) if Instant::now() < done && !stop.load(Ordering::Relaxed) => {
                thread::sleep(Duration::from_millis(35));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    output.seek(SeekFrom::Start(0)).ok()?;
    let mut body = Vec::new();
    output.take(LIMIT + 1).read_to_end(&mut body).ok()?;
    (body.len() <= LIMIT as usize).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_in_requires_a_nonempty_location_and_cache_is_scoped() {
        let now = Instant::now();
        let mut weather = Weather::new(now, None);
        assert!(!weather.update(now, None));
        assert!(!weather.update(now, Some("   ")));
        assert!(weather.task.is_none());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.toml");
        let reading = Reading {
            temperature_2m: 0.0,
            weather_code: 0,
            fetched: elapsed() - 4000,
        };
        save_cache(
            &path,
            Cache {
                location: "London".into(),
                reading,
            },
        );
        assert!(load_cache(&path, "Paris").is_none());
        weather.read = load_cache(&path, "London");
        let mut text = String::new();
        weather.text(WeatherUnit::Fahrenheit, true, &mut text);
        assert_eq!(text, "32F  Clear (cached) / Open-Meteo");
        assert!(coordinates("27.7, 85.3").is_some());
        assert!(coordinates("99, 85.3").is_none());
    }
}
