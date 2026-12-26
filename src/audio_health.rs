use std::time::{Duration, Instant};

/// Estimate a track gain from up to 12 seconds of active audio before volume and EQ.
/// Skip quiet passages so fades and rests do not boost the next transient.
pub(crate) struct Level {
    energy: f64,
    measured: f64,
    gain: f64,
    zeros: usize,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            energy: 0.0,
            measured: 0.0,
            gain: 1.0,
            zeros: 0,
        }
    }
}

impl Level {
    pub fn seek(&mut self) {
        self.zeros = 0;
    }

    pub fn process(&mut self, pcm: &mut [f64], rate: usize, normalize: bool) -> bool {
        if pcm.is_empty() || rate == 0 {
            return false;
        }
        if pcm.iter().any(|x| x.is_finite() && x.abs() > 0.00001) {
            self.zeros = 0;
        } else {
            self.zeros = self.zeros.saturating_add(pcm.len());
            return self.zeros >= 30 * rate;
        }
        if !normalize {
            self.energy = 0.0;
            self.measured = 0.0;
            self.gain = 1.0;
            return false;
        }
        let dt = pcm.len() as f64 / rate as f64;
        if self.measured < 12.0 {
            let power = pcm.iter().map(|x| x * x).sum::<f64>() / pcm.len() as f64;
            // Do not chase rests, fades, or a single attack. Freeze after calibration.
            if power.is_finite() && power >= 0.001 {
                let active = dt.min(12.0 - self.measured);
                self.energy += active * power;
                self.measured += active;
            }
        }
        let target = if self.measured >= 0.4 {
            (0.13 / (self.energy / self.measured).sqrt()).clamp(0.35, 1.25)
        } else {
            1.0
        };
        let delta = (target - self.gain) * (1.0 - (-dt / 1.0).exp()) / pcm.len().div_ceil(2) as f64;
        for frame in pcm.chunks_mut(2) {
            self.gain += delta;
            for x in frame {
                *x = (*x * self.gain).clamp(-1.0, 1.0);
            }
        }
        false
    }
}

#[derive(Default)]
pub(crate) struct Progress {
    last: Option<(u64, u64, u32, Instant)>,
}
impl Progress {
    pub fn stalled(&mut self, key: Option<(u64, u64, u32)>, now: Instant) -> bool {
        let Some((generation, seek, ms)) = key else {
            self.last = None;
            return false;
        };
        if let Some((g, s, p, at)) = self.last
            && (generation, seek, ms) == (g, s, p)
        {
            return now.saturating_duration_since(at) >= Duration::from_secs(18);
        }
        self.last = Some((generation, seek, ms, now));
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn level_is_opt_in_and_silence_is_consecutive() {
        let mut l = Level::default();
        let mut samples = [0.6; 100];
        assert!(!l.process(&mut samples, 100, false));
        assert_eq!(samples, [0.6; 100]);
        for _ in 0..8 {
            samples.fill(0.6);
            l.process(&mut samples, 100, true);
        }
        assert!(samples[99] < 0.3 && samples[99] > 0.1);
        assert!(!l.process(&mut [0.0; 2999], 100, true));
        assert!(!l.process(&mut [0.02], 100, true));
        assert!(!l.process(&mut [0.0; 2999], 100, false));
        assert!(l.process(&mut [0.0], 100, false));
    }
    #[test]
    fn stable_after_calibration_and_seek() {
        let mut level = Level::default();
        for _ in 0..25 {
            level.process(&mut [0.26; 100], 100, true);
        }
        level.seek();
        for input in [0.01, 0.75, 0.05, 0.31] {
            let mut pcm = [input; 100];
            level.process(&mut pcm, 100, true);
            assert!((pcm[99] - input * 0.5).abs() < 1e-6);
            assert_eq!(pcm[0], pcm[1]);
        }
    }

    #[test]
    fn progress_resets_on_pause_seek_and_track_change() {
        let mut p = Progress::default();
        let t = Instant::now();
        let later = t + Duration::from_secs(19);
        assert!(!p.stalled(Some((1, 1, 80)), t));
        assert!(p.stalled(Some((1, 1, 80)), later));
        assert!(!p.stalled(Some((1, 2, 80)), later));
        assert!(!p.stalled(None, later));
        assert!(!p.stalled(Some((1, 2, 80)), later + Duration::from_secs(40)));
        assert!(!p.stalled(Some((2, 2, 80)), later + Duration::from_secs(80)));
    }
}
