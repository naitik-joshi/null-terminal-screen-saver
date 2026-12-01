use std::{
    env, fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::terminal::Transport;

const BINS: usize = 2_001;
const LONG_BIN_US: usize = 10_000;
const LONG_BINS: usize = 1_001;
const BIN_US: usize = 100;

struct Intervals {
    bins: Box<[u32]>,
    last: Option<Instant>,
    count: u64,
}

impl Default for Intervals {
    fn default() -> Self {
        Self {
            bins: vec![0; BINS + LONG_BINS].into_boxed_slice(),
            last: None,
            count: 0,
        }
    }
}

impl Intervals {
    fn record(&mut self, now: Instant) {
        if let Some(prev) = self.last.replace(now) {
            let micros = now.duration_since(prev).as_micros();
            let fine = (BINS * BIN_US) as u128;
            let bin = if micros < fine {
                (micros / BIN_US as u128) as usize
            } else {
                BINS + ((micros - fine) / LONG_BIN_US as u128).min((LONG_BINS - 1) as u128) as usize
            };
            self.bins[bin] += 1;
            self.count += 1;
        }
    }

    fn percentile(&self, percent: u64) -> Option<f64> {
        if self.count == 0 {
            return None;
        }
        let rank = (self.count * percent).div_ceil(100);
        let mut observed = 0;
        let bin = self
            .bins
            .iter()
            .position(|&n| {
                observed += u64::from(n);
                observed >= rank
            })
            .unwrap_or(BINS + LONG_BINS - 1);
        let micros = if bin < BINS {
            bin * BIN_US
        } else {
            BINS * BIN_US + (bin - BINS) * LONG_BIN_US
        };
        Some(micros as f64 / 1_000.0)
    }
}

pub struct FrameReport {
    path: PathBuf,
    warm_until: Instant,
    first: Option<(Instant, Transport)>,
    frames: u64,
    skipped: u64,
    coalesced: u64,
    missed: u64,
    audio_frames: u64,
    pointer_frames: u64,
    work: Duration,
    generated_at: Intervals,
    completed_at: Intervals,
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
            frames: 0,
            skipped: 0,
            coalesced: 0,
            missed: 0,
            audio_frames: 0,
            pointer_frames: 0,
            work: Duration::ZERO,
            generated_at: Intervals::default(),
            completed_at: Intervals::default(),
        })
    }

    pub fn generated(
        &mut self,
        at: Instant,
        work: Duration,
        coalesced: bool,
        missed: u32,
        transport: Transport,
    ) {
        if at < self.warm_until {
            return;
        }
        self.first.get_or_insert((at, transport));
        self.generated_at.record(at);
        self.frames += 1;
        self.coalesced += u64::from(coalesced);
        self.missed += u64::from(missed);
        self.work += work;
    }

    pub fn activity(&mut self, presence: f32, pointer: bool) {
        if self.first.is_some() {
            self.audio_frames += u64::from(presence > 0.22);
            self.pointer_frames += u64::from(pointer);
        }
    }

    pub fn completed(&mut self, transport: Transport) {
        if let (Some((first, _)), Some(at)) = (self.first, transport.last_complete)
            && at >= first
            && self.completed_at.last != Some(at)
        {
            self.completed_at.record(at);
        }
    }

    pub fn unchanged(&mut self) {
        self.skipped += u64::from(self.first.is_some());
    }

    pub fn write(self, transport: Transport) -> io::Result<()> {
        let Some(((first, initial), last)) = self.first.zip(self.generated_at.last) else {
            return Ok(());
        };
        let seconds = last.duration_since(first).as_secs_f64().max(0.001);
        let count = transport.completed - initial.completed;
        let payload = serde_json::json!({
            "frames": self.frames, "skipped": self.skipped, "coalesced": self.coalesced,
            "missed": self.missed, "audio_frames": self.audio_frames, "pointer_frames": self.pointer_frames, "writes": count, "slices": transport.slices - initial.slices,
            "syscalls": transport.writes - initial.writes, "bytes": transport.bytes - initial.bytes,
            "stalls": transport.stalls - initial.stalls, "fps": self.generated_at.count as f64 / seconds,
            "completed_fps": count as f64 / seconds, "p50_ms": self.generated_at.percentile(50),
            "p95_ms": self.generated_at.percentile(95), "p99_ms": self.generated_at.percentile(99),
            "draw_p50_ms": self.completed_at.percentile(50), "draw_p95_ms": self.completed_at.percentile(95),
            "draw_p99_ms": self.completed_at.percentile(99),
            "mean_work_ms": self.work.as_secs_f64() * 1000.0 / self.frames as f64,
        });
        fs::write(self.path, payload.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_draw_intervals_keep_their_real_scale() {
        let mut intervals = Intervals::default();
        let mut now = Instant::now();
        intervals.record(now);
        assert_eq!(intervals.percentile(99), None);
        for period in [16, 16, 17, 33, 1024] {
            now += Duration::from_millis(period);
            intervals.record(now);
        }
        assert_eq!(intervals.percentile(50), Some(17.0));
        assert!((1000.0..1025.0).contains(&intervals.percentile(99).unwrap()));
    }
}
