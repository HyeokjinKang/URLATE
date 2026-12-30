//! judge.rs
//! Timing windows and score rules. Mirrors public/modules/utils.js.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Judge {
    Perfect,
    Great,
    Good,
    Bad,
    Miss,
}

impl Judge {
    pub fn name(self) -> &'static str {
        match self {
            Judge::Perfect => "Perfect",
            Judge::Great => "Great",
            Judge::Good => "Good",
            Judge::Bad => "Bad",
            Judge::Miss => "Miss",
        }
    }
}

pub const PRESS_WINDOW_FRAMES: f64 = 18.0;
pub const RELEASE_LATE_FRAMES: f64 = 16.0;

pub fn ms_to_frames(ms: f64) -> f64 {
    ms * 60.0 / 1000.0
}

pub fn judge_timing(frames: f64) -> Judge {
    let f = frames.abs();
    if f <= 3.0 {
        Judge::Perfect
    } else if f <= 7.0 {
        Judge::Great
    } else if f <= 12.0 {
        Judge::Good
    } else if f <= PRESS_WINDOW_FRAMES {
        Judge::Bad
    } else {
        Judge::Miss
    }
}

pub fn judge_release_timing(frames: f64) -> Judge {
    if (-3.0..=5.0).contains(&frames) {
        Judge::Perfect
    } else if (-8.0..=10.0).contains(&frames) {
        Judge::Great
    } else if (-14.0..=RELEASE_LATE_FRAMES).contains(&frames) {
        Judge::Good
    } else if frames > RELEASE_LATE_FRAMES {
        Judge::Bad
    } else {
        Judge::Miss
    }
}

pub fn judge_wheel_timing(frames: f64) -> Judge {
    let f = frames.abs();
    if f <= 5.0 {
        Judge::Perfect
    } else if f <= 12.0 {
        Judge::Great
    } else if f <= PRESS_WINDOW_FRAMES {
        Judge::Good
    } else {
        Judge::Miss
    }
}

pub fn hold_tick_count(duration: f64) -> u32 {
    (duration.ceil() - 1.0).max(0.0) as u32 + 2
}

/// Score multiplier of a playback rate.
pub fn rate_factor(rate: f64) -> f64 {
    if rate >= 1.0 {
        rate * 0.5 + 0.5
    } else {
        rate * rate * 1.3 - 0.3
    }
}

/// Math.round of JavaScript.
pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// Number(x.toPrecision(10)) of JavaScript.
pub fn to_precision_10(x: f64) -> f64 {
    format!("{x:.9e}").parse().unwrap_or(x)
}

/// x.toFixed(digits) of JavaScript, which rounds exact ties away from zero.
pub fn to_fixed(x: f64, digits: usize) -> String {
    const EXTRA: usize = 25;
    let exact = format!("{:.*}", digits + EXTRA, x.abs());
    let tail = &exact[exact.len() - EXTRA..];
    let tie = tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0');
    let x = if !tie {
        x
    } else if x < 0.0 {
        x.next_down()
    } else {
        x.next_up()
    };
    format!("{x:.digits$}")
}

pub fn round_to(x: f64, digits: usize) -> f64 {
    to_fixed(x, digits).parse().unwrap_or(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_windows() {
        assert_eq!(judge_timing(-3.0), Judge::Perfect);
        assert_eq!(judge_timing(3.01), Judge::Great);
        assert_eq!(judge_timing(12.0), Judge::Good);
        assert_eq!(judge_timing(18.0), Judge::Bad);
        assert_eq!(judge_timing(18.1), Judge::Miss);
    }

    #[test]
    fn release_windows_are_asymmetric() {
        assert_eq!(judge_release_timing(5.0), Judge::Perfect);
        assert_eq!(judge_release_timing(-5.0), Judge::Great);
        assert_eq!(judge_release_timing(16.0), Judge::Good);
        assert_eq!(judge_release_timing(16.1), Judge::Bad);
        assert_eq!(judge_release_timing(-14.1), Judge::Miss);
    }

    #[test]
    fn wheel_has_no_bad() {
        assert_eq!(judge_wheel_timing(5.0), Judge::Perfect);
        assert_eq!(judge_wheel_timing(18.0), Judge::Good);
        assert_eq!(judge_wheel_timing(18.1), Judge::Miss);
    }

    #[test]
    fn fixed_matches_javascript() {
        assert_eq!(to_fixed(96.25, 1), "96.3");
        assert_eq!(to_fixed(-96.25, 1), "-96.3");
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(100.0, 1), "100.0");
    }

    #[test]
    fn hold_ticks() {
        assert_eq!(hold_tick_count(0.5), 2);
        assert_eq!(hold_tick_count(1.0), 2);
        assert_eq!(hold_tick_count(4.0), 5);
    }
}
