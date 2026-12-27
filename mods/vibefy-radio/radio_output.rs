// The worker exists solely to feed the game. It must NEVER be raised to
// desktop output level, even on pause, ungraceful exit, or a stale heartbeat.
pub struct RadioOutput {
    last_check: Option<Instant>,
}

fn safe_level(level: f32, muted: bool) -> bool {
    !muted && level.is_finite() && level > 0.0 && level <= V_LOW * 1.5
}

impl RadioOutput {
    pub fn new() -> Self {
        Self { last_check: None }
    }

    pub fn tick(&mut self, on: bool) {
        if !on {
            self.shutdown();
            return;
        }
        let was_feeding = feeding();
        if was_feeding
            && self
                .last_check
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            return;
        }
        self.last_check = Some(Instant::now());
        let sessions = unsafe { spotify_sessions() };
        let mut changed = false;
        let mut safe = !sessions.is_empty();
        for session in &sessions {
            unsafe {
                // Only attenuate. Never unmute a user-muted session.
                if session.GetMasterVolume().is_ok_and(|v| v > V_LOW) {
                    if session.SetMasterVolume(V_LOW, std::ptr::null()).is_err() {
                        safe = false;
                    } else {
                        changed = true;
                    }
                }
                safe &= matches!((session.GetMasterVolume(), session.GetMute()),
                    (Ok(level), Ok(mute)) if safe_level(level, mute.as_bool()));
            }
        }
        if changed {
            let hold = if was_feeding { HOLD } else { HOLD_PAUSED };
            HOLD_UNTIL.store(
                (crate::beat::now_s() + hold.as_secs_f64()).to_bits(),
                Ordering::SeqCst,
            );
            VOL_EVENT.store(1, Ordering::Relaxed);
            VOL_GEN.fetch_add(1, Ordering::Relaxed);
        }
        if !safe {
            self.shutdown();
            return;
        }
        COMP.store((1.0 / V_LOW).to_bits(), Ordering::SeqCst);
        if !FEED.swap(true, Ordering::SeqCst) {
            log("inject: radio route active");
        }
    }

    pub fn shutdown(&mut self) {
        if FEED.swap(false, Ordering::SeqCst) {
            log("inject: radio route stopped");
        }
        COMP.store(1f32.to_bits(), Ordering::SeqCst);
        self.last_check = None;
    }
}

impl Drop for RadioOutput {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[test]
fn desktop_level_and_muted_sessions_never_arm_playback() {
    assert!(safe_level(V_LOW, false));
    assert!(!safe_level(V_LOW, true));
    for level in [0.0, 1.0, 0.2, 0.001, f32::NAN, f32::INFINITY] {
        assert!(!safe_level(level, false));
    }
}
