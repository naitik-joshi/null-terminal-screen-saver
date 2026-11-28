use std::{
    env, fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

const BINS: usize = 2_001;
const BIN_US: usize = 100;

pub struct FrameReport {
    path: PathBuf,
    first: Option<Instant>,
    last: Option<Instant>,
    frames: u64,
    writes: u64,
    bytes: u64,
    work: Duration,
    intervals: [u32; BINS],
}

impl FrameReport {
    pub fn from_env() -> Option<Self> {
        let path = env::var_os("NULL_FRAME_REPORT").filter(|value| !value.is_empty())?;
        Some(Self {
            path: path.into(),
            first: None,
            last: None,
            frames: 0,
            writes: 0,
            bytes: 0,
            work: Duration::ZERO,
            intervals: [0; BINS],
        })
    }

    pub fn record(&mut self, at: Instant, work: Duration, bytes: usize) {
        self.first.get_or_insert(at);
        if let Some(prev) = self.last.replace(at) {
            let bin =
                (at.duration_since(prev).as_micros() / BIN_US as u128).min((BINS - 1) as u128);
            self.intervals[bin as usize] += 1;
        }
        self.frames += 1;
        self.writes += u64::from(bytes > 0);
        self.bytes += bytes as u64;
        self.work += work;
    }

    pub fn write(self) -> io::Result<()> {
        let Some((first, last)) = self.first.zip(self.last) else {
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
        let fps = if seconds > 0.0 {
            samples as f64 / seconds
        } else {
            0.0
        };
        let work_ms = self.work.as_secs_f64() * 1_000.0 / self.frames as f64;
        fs::write(
            self.path,
            format!(
                "{{\"frames\":{},\"fps\":{fps:.4},\"p95_ms\":{p95:.2},\"mean_work_ms\":{work_ms:.4},\"writes\":{},\"bytes\":{}}}\n",
                self.frames, self.writes, self.bytes
            ),
        )
    }
}
