use std::{
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub struct Battery {
    text: Option<String>,
    task: Option<JoinHandle<Option<String>>>,
    due: Instant,
}

impl Battery {
    pub fn new(now: Instant) -> Self {
        Self {
            text: None,
            task: None,
            due: now,
        }
    }

    pub fn update(&mut self, now: Instant, enabled: bool) -> bool {
        let mut changed = false;
        if self.task.as_ref().is_some_and(JoinHandle::is_finished) {
            let next = self
                .task
                .take()
                .and_then(|thread| thread.join().ok())
                .flatten();
            changed = enabled && next != self.text;
            self.text = if enabled { next } else { None };
        }
        if !enabled {
            self.due = now;
            return self.text.take().is_some() || changed;
        }
        if self.task.is_none() && now >= self.due {
            self.due = now + Duration::from_secs(60);
            self.task = thread::Builder::new()
                .name("battery".into())
                .spawn(fetch)
                .ok();
        }
        changed
    }

    pub fn deadline(&self, now: Instant, enabled: bool) -> Option<Instant> {
        enabled.then(|| {
            if self.task.is_some() {
                now + Duration::from_millis(200)
            } else {
                self.due
            }
        })
    }

    pub fn text(&self) -> &str {
        self.text.as_deref().unwrap_or("")
    }
}

impl Drop for Battery {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            let _ = task.join();
        }
    }
}

fn label(percent: u8, powered: bool) -> Option<String> {
    (percent <= 100).then(|| {
        if powered {
            format!("Battery {percent}% / AC")
        } else {
            format!("Battery {percent}%")
        }
    })
}

#[cfg(target_os = "macos")]
fn fetch() -> Option<String> {
    let output = std::process::Command::new("/usr/bin/pmset")
        .args(["-g", "batt"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = std::str::from_utf8(&output.stdout).ok()?;
    let battery = text.lines().find(|line| line.contains("InternalBattery"))?;
    let percent = battery
        .split_once('%')?
        .0
        .split_ascii_whitespace()
        .last()?
        .parse()
        .ok()?;
    label(percent, text.lines().next()?.contains("AC Power"))
}

#[cfg(target_os = "linux")]
fn fetch() -> Option<String> {
    use std::fs;
    let batteries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in batteries.flatten() {
        let path = entry.path();
        if fs::read_to_string(path.join("type")).is_ok_and(|value| value.trim() == "Battery")
            && let Ok(raw) = fs::read_to_string(path.join("capacity"))
            && let Ok(percent) = raw.trim().parse::<u8>()
        {
            let charging = fs::read_to_string(path.join("status"))
                .is_ok_and(|s| matches!(s.trim(), "Charging" | "Full"));
            return label(percent, charging);
        }
    }
    None
}

#[cfg(windows)]
fn fetch() -> Option<String> {
    #[repr(C)]
    struct PowerStatus {
        ac_line: u8,
        battery_flag: u8,
        battery_percent: u8,
        system_status: u8,
        remaining: u32,
        full: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemPowerStatus(status: *mut PowerStatus) -> i32;
    }
    let mut status = std::mem::MaybeUninit::uninit();
    // On success the Windows API initializes the caller's SYSTEM_POWER_STATUS.
    if unsafe { GetSystemPowerStatus(status.as_mut_ptr()) } == 0 {
        return None;
    }
    let status = unsafe { status.assume_init() };
    if status.battery_flag == 255 || status.battery_flag & 128 != 0 {
        return None;
    }
    label(status.battery_percent, status.ac_line == 1)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn fetch() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batteries_must_report_a_real_percentage() {
        assert_eq!(label(55, true).as_deref(), Some("Battery 55% / AC"));
        assert!(label(255, false).is_none());
    }
}
