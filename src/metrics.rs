use std::{
    env, fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::terminal::Transport;

const BINS: usize = 2_001;
const BIN_US: usize = 100;

pub struct FrameReport {
    path: PathBuf,
    warm_until: Instant,
    first: Option<(Instant, Transport)>,
    last: Option<Instant>,
    frames: u64,
    skipped: u64,
    coalesced: u64,
    work: Duration,
    intervals: [u32; BINS],
}

impl FrameReport {
    pub fn from_env() -> Option<Self> {
        let path = env::var_os("NULL_FRAME_REPORT").filter(|value| !value.is_empty())?;
        let warmup = env::var("NULL_FRAME_WARMUP")
            .ok()
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|value| (0.0..=120.0).contains(value))
            .unwrap_or(0.0);
        Some(Self {
            path: path.into(),
            warm_until: Instant::now() + Duration::from_secs_f64(warmup),
            first: None,
            last: None,
            frames: 0,
            skipped: 0,
            coalesced: 0,
            work: Duration::ZERO,
            intervals: [0; BINS],
        })
    }

    pub fn generated(
        &mut self,
        at: Instant,
        work: Duration,
        coalesced: bool,
        transport: Transport,
    ) {
        if at < self.warm_until {
            return;
        }
        self.first.get_or_insert((at, transport));
        if let Some(prev) = self.last.replace(at) {
            let bin =
                (at.duration_since(prev).as_micros() / BIN_US as u128).min((BINS - 1) as u128);
            self.intervals[bin as usize] += 1;
        }
        self.frames += 1;
        self.coalesced += u64::from(coalesced);
        self.work += work;
    }

    pub fn unchanged(&mut self) {
        if self.first.is_some() {
            self.skipped += 1;
        }
    }

    pub fn write(self, transport: Transport) -> io::Result<()> {
        let Some(((first, initial), last)) = self.first.zip(self.last) else {
            return Ok(());
        };
        let seconds = last.duration_since(first).as_secs_f64();
        let samples = self.frames.saturating_sub(1);
        let mut count = 0;
        let p95 = self
            .intervals
            .iter()
            .position(|&n| {
                count += u64::from(n);
                count >= (samples * 95).div_ceil(100)
            })
            .unwrap_or(BINS - 1) as f64
            * BIN_US as f64
            / 1_000.0;
        let writes = transport.completed - initial.completed;
        let slices = transport.slices - initial.slices;
        let bytes = transport.bytes - initial.bytes;
        let stalls = transport.stalls - initial.stalls;
        let fps = if seconds > 0.0 {
            samples as f64 / seconds
        } else {
            0.0
        };
        let completed_fps = if seconds > 0.0 {
            writes as f64 / seconds
        } else {
            0.0
        };
        let work_ms = self.work.as_secs_f64() * 1_000.0 / self.frames as f64;
        fs::write(
            self.path,
            format!(
                "{{\"frames\":{},\"skipped\":{},\"coalesced\":{},\"writes\":{writes},\"slices\":{slices},\"bytes\":{bytes},\"stalls\":{stalls},\"fps\":{fps:.3},\"completed_fps\":{completed_fps:.3},\"p95_ms\":{p95:.2},\"mean_work_ms\":{work_ms:.4}}}\n",
                self.frames, self.skipped, self.coalesced
            ),
        )
    }
}
