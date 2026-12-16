//! Bounded stereo tail held only for a prepared automatic transition.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Tail {
    samples: Vec<f32>,
    offset: usize,
    destination: String,
    generation: u64,
    deadline: Option<Instant>,
}

impl Tail {
    pub fn capture(&mut self, next: String, generation: u64) {
        self.destination = next;
        self.generation = generation.wrapping_add(1);
    }

    pub fn collecting(&self) -> bool {
        !self.destination.is_empty() && self.deadline.is_none()
    }

    pub fn append(&mut self, samples: &[f64]) {
        self.samples.extend(samples.iter().map(|&s| s as f32));
    }

    pub fn restore(&mut self) -> Vec<f64> {
        std::mem::take(self)
            .samples
            .into_iter()
            .map(f64::from)
            .collect()
    }
    pub fn finish(&mut self) {
        self.deadline = Some(Instant::now() + Duration::from_secs(2));
    }

    pub fn matches(&self, generation: u64, uri: &str) -> bool {
        self.generation == generation
            && self.destination == uri
            && self.deadline.is_some_and(|at| Instant::now() <= at)
    }

    pub fn mix(&mut self, buffer: &mut [f64]) {
        if self.samples.is_empty() {
            return;
        }
        let frames = (self.samples.len() / 2).saturating_sub(1).max(1);
        for stereo in buffer.chunks_exact_mut(2) {
            if self.offset + 1 >= self.samples.len() {
                break;
            }
            let t = (self.offset / 2) as f64 / frames as f64;
            // Smooth complementary gains avoid a level spike on correlated audio.
            let gain = t * t * (3.0 - 2.0 * t);
            for channel in stereo {
                *channel = f64::from(self.samples[self.offset]) * (1.0 - gain) + *channel * gain;
                self.offset += 1;
            }
        }
        if self.offset >= self.samples.len() {
            *self = Self::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_stereo_overlap_and_generation_guard() {
        let mut tail = Tail::default();
        tail.capture("B".into(), 5);
        tail.append(&[1., -1., 1., -1., 1., -1.]);
        tail.finish();
        assert!(!tail.matches(7, "B"));
        assert!(!tail.matches(6, "C"));
        assert!(tail.matches(6, "B"));
        let mut a = [0., 0., 0., 0.];
        tail.mix(&mut a);
        assert_eq!(a, [1., -1., 0.5, -0.5]);
        let mut b = [0.1, 0.2, 0.3, 0.4];
        tail.mix(&mut b);
        assert_eq!(b, [0.1, 0.2, 0.3, 0.4]);
        assert!(tail.samples.is_empty());
    }
}
