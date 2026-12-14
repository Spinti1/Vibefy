use std::time::{Duration, Instant};

/// Slow, gated RMS levelling. Measure before the user's volume and EQ.
/// Skip quiet passages so fades and rests do not boost the next transient.
pub(crate) struct Level {
    energy: f64,
    gain: f64,
    zeros: usize,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            energy: 0.0,
            gain: 1.0,
            zeros: 0,
        }
    }
}

impl Level {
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
            return false;
        }
        let power = pcm.iter().map(|x| x * x).sum::<f64>() / pcm.len() as f64;
        let dt = pcm.len() as f64 / rate as f64;
        if power.is_finite() && power > 0.0001 {
            let time = if power > self.energy { 0.6 } else { 6.0 };
            self.energy = if self.energy == 0.0 {
                power
            } else {
                self.energy + (power - self.energy) * (1.0 - (-dt / time).exp())
            };
        }
        let target = if self.energy > 0.0 {
            (0.13 / self.energy.sqrt()).clamp(0.35, 1.41)
        } else {
            1.0
        };
        let delta = (target - self.gain) * (1.0 - (-dt / 0.5).exp()) / pcm.len() as f64;
        for x in pcm {
            self.gain += delta;
            *x = (*x * self.gain).clamp(-1.0, 1.0);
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
