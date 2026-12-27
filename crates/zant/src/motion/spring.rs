//! Interruptible 1D motion, ported from Apple Design & Animation's spring.js.
//! The caller owns the clock and requests repaints while `step` returns true.
#![forbid(unsafe_code)]

use super::motion::enabled;
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AppleSpring {
    #[default]
    Smooth,
    Snappy,
    Popover,
    Sheet,
    Press,
    Interactive,
    Bouncy,
}

impl AppleSpring {
    /// (Response in seconds, bounce). Damping fraction = 1 − bounce.
    pub const fn parameters(self) -> (f64, f64) {
        match self {
            Self::Smooth => (0.35, 0.00),
            Self::Snappy => (0.28, 0.15),
            Self::Popover => (0.24, 0.05),
            Self::Sheet => (0.38, 0.00),
            Self::Press => (0.20, 0.10),
            Self::Interactive => (0.15, 0.00),
            Self::Bouncy => (0.40, 0.30),
        }
    }
}

/// A spring with velocity in units/second. Double precision also keeps small
/// steps near a large scroll offset from rounding back to the same position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    value: f64,
    velocity: f64,
    target: f64,
    stiffness: f64,
    damping: f64,
    precision: f64,
    velocity_precision: f64,
}

impl Spring {
    /// Starts at rest with pixel tolerances.
    pub fn new(value: f64, preset: AppleSpring) -> Self {
        let mut spring = Self {
            value,
            target: value,
            velocity: 0.0,
            stiffness: 0.0,
            damping: 0.0,
            precision: 0.05,
            velocity_precision: 0.5,
        };
        spring.set_preset(preset);
        spring
    }

    /// For normalized values (e.g. a slider), use `with_precision(0.001, 0.02)`.
    #[must_use]
    pub fn with_precision(mut self, position: f64, velocity: f64) -> Self {
        self.precision = position.max(f64::EPSILON);
        self.velocity_precision = velocity.max(f64::EPSILON);
        self
    }

    /// Change the response mid-gesture without resetting position or momentum.
    pub fn set_preset(&mut self, preset: AppleSpring) {
        let (response, bounce) = preset.parameters();
        let omega = TAU / response;
        // Mass cancels from both terms of acceleration.
        self.stiffness = omega * omega;
        self.damping = 2.0 * omega * (1.0 - bounce);
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn velocity(&self) -> f64 {
        self.velocity
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    pub fn is_animating(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }

    pub fn jump(&mut self, target: f64) {
        self.target = target;
        self.value = target;
        self.velocity = 0.0;
    }

    /// Keep the current velocity, including during a reversal.
    pub fn retarget(&mut self, target: f64) {
        self.retarget_with_velocity(target, self.velocity);
    }

    /// Carry a gesture's release velocity into the spring. Ignore invalid samples.
    pub fn retarget_with_velocity(&mut self, target: f64, velocity: f64) {
        if !enabled() {
            self.jump(target);
            return;
        }
        self.target = target;
        if velocity.is_finite() {
            self.velocity = velocity;
        }
    }

    /// Advance by elapsed seconds. Returns whether to schedule another frame.
    pub fn step(&mut self, dt: f64) -> bool {
        if !enabled() {
            self.jump(self.target);
            return false;
        }
        if !(self.is_animating() && dt > 0.0 && dt.is_finite()) {
            return self.is_animating();
        }
        // At most four semi-implicit Euler steps, even after a long suspension.
        // For the stiffest preset, omega * h <= 0.35.
        let mut remaining = dt.min(0.032);
        while remaining > 0.0 {
            let h = remaining.min(1.0 / 120.0);
            let a = self.stiffness * (self.target - self.value) - self.damping * self.velocity;
            self.velocity += a * h;
            self.value += self.velocity * h;
            remaining -= h;
        }
        if (self.target - self.value).abs() < self.precision
            && self.velocity.abs() < self.velocity_precision
        {
            self.jump(self.target);
        }
        self.is_animating()
    }
}

/// Signed overscroll resistance. Use 0.55 for the standard coefficient.
pub fn rubber_band(overscroll: f64, dim: f64, c: f64) -> f64 {
    if dim <= 0.0 || c <= 0.0 || overscroll == 0.0 {
        return 0.0;
    }
    overscroll.signum() * (1.0 - 1.0 / (1.0 + overscroll.abs() * c / dim)) * dim
}

/// Predicted additional displacement from units/second and per-ms retention
/// (0.998 for free motion, 0.99 for a fast stop). Invalid rates give no throw.
pub fn project(v0: f64, r: f64) -> f64 {
    if !(0.0..1.0).contains(&r) {
        return 0.0;
    }
    v0 / 1000.0 * (r / (1.0 - r))
}

/// Decay after 18 ms of inactivity and cap the release at 1400 px/s.
pub fn release_velocity_decay(velocity: f64, elapsed_ms: f64) -> f64 {
    release_velocity_decay_capped(velocity, elapsed_ms, 1400.0)
}

/// Like [`release_velocity_decay`] with a caller-supplied speed limit.
pub fn release_velocity_decay_capped(velocity: f64, elapsed_ms: f64, max_velocity: f64) -> f64 {
    let factor = (-(elapsed_ms - 18.0).max(0.0) / 28.0).exp();
    let limit = max_velocity.max(0.0);
    (velocity * factor).clamp(-limit, limit)
}

/// Scale factors and lens activation for a horizontal drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiquidStretch {
    pub scale_x: f64,
    pub scale_y: f64,
    pub pull: f64,
    pub morphing: bool,
    pub intensity: f64,
}

/// Skill defaults, with lift progress in 0..=1 and velocity in logical px/s.
/// A control can apply its own uniform lift scale to both axes.
pub fn liquid_stretch(vx: f64, lifted: f64) -> LiquidStretch {
    let (speed, lift) = if enabled() {
        (vx.abs(), lifted.clamp(0.0, 1.0))
    } else {
        (0.0, 0.0)
    };
    let pull = (speed / 3500.0).min(0.14) * lift;
    LiquidStretch {
        scale_x: 1.0 + pull,
        scale_y: 1.0 - pull / 2.0,
        pull,
        morphing: speed > 30.0 || lift > 0.05,
        intensity: pull / 0.14,
    }
}

#[cfg(test)]
mod tests {
    use super::AppleSpring::*;
    use super::*;

    const PRESETS: [AppleSpring; 7] = [Smooth, Snappy, Popover, Sheet, Press, Interactive, Bouncy];

    #[test]
    fn matches_skill_after_32ms_from_gesture_release() {
        // spring.js: createSpring({ ...preset, value: 0 }), setTarget(100, 230),
        // _stepForTest(0.032). Check velocity as well as displacement.
        for (preset, position, speed) in [
            (Smooth, 18.286464624225, 673.321946965185),
            (Snappy, 25.693663389382, 954.258240622919),
            (Popover, 29.934206308345, 1055.338967620329),
            (Sheet, 16.596319279596, 611.512202886183),
            (Press, 38.538958963601, 1294.523098011952),
            (Interactive, 50.197741821007, 1387.920204515547),
            (Bouncy, 17.434477460936, 670.925112448067),
        ] {
            let mut spring = Spring::new(0.0, preset);
            spring.retarget_with_velocity(100.0, 230.0);
            assert!(spring.step(0.032));
            assert!((spring.value() - position).abs() < 1e-9, "{preset:?}");
            assert!((spring.velocity() - speed).abs() < 1e-9, "{preset:?}");
        }
    }

    #[test]
    fn all_presets_converge_at_each_frame_rate_even_after_suspension() {
        for preset in PRESETS {
            for hz in [30, 60, 120] {
                for suspend in [false, true] {
                    let mut spring = Spring::new(-50.0, preset);
                    spring.retarget_with_velocity(100.0, -1400.0);
                    for frame in 0..hz * 2 {
                        if suspend && frame == 2 {
                            let mut reference = spring;
                            reference.step(0.032);
                            spring.step(5.0);
                            assert_eq!(spring, reference);
                        }
                        let active = spring.step(1.0 / f64::from(hz));
                        assert!(spring.value().abs() < 200.0 && spring.velocity().is_finite());
                        if !active {
                            break;
                        }
                    }
                    assert!(!spring.is_animating(), "{hz} Hz {preset:?}");
                    assert_eq!((spring.value(), spring.velocity()), (100.0, 0.0));
                    assert!(!spring.step(5.0));
                }
            }
        }
    }

    #[test]
    fn equal_elapsed_time_matches_at_60_and_120_hz() {
        for preset in PRESETS {
            let mut a = Spring::new(0.0, preset);
            a.retarget(100.0);
            let mut b = a;
            for _ in 0..12 {
                a.step(1.0 / 60.0);
                b.step(1.0 / 120.0);
                b.step(1.0 / 120.0);
                assert_eq!(a, b);
            }
        }
    }

    #[test]
    fn interruption_preserves_momentum_and_jump_clears_it() {
        let mut spring = Spring::new(0.0, Interactive).with_precision(0.001, 0.02);
        spring.retarget(1.0);
        spring.step(0.01);
        let state = (spring.value(), spring.velocity());
        assert!(state.1 > 0.0);
        spring.set_preset(Snappy);
        spring.retarget(0.0);
        assert_eq!((spring.value(), spring.velocity()), state);
        spring.retarget_with_velocity(0.5, -2.0);
        spring.retarget_with_velocity(1.0, f64::NAN);
        let before = spring;
        for dt in [0.0, -0.1, f64::NAN, f64::INFINITY] {
            assert!(spring.step(dt));
            assert_eq!(spring, before);
        }
        assert_eq!(spring.velocity(), -2.0);
        spring.jump(0.25);
        assert!(!spring.is_animating());
        assert_eq!(spring.target(), 0.25);
    }

    #[test]
    fn stretch_follows_lift_and_caps_speed_in_either_direction() {
        let idle = liquid_stretch(30.0, -0.5);
        assert!(!idle.morphing);
        assert_eq!((idle.scale_x, idle.scale_y), (1.0, 1.0));
        let moving = liquid_stretch(-350.0, 0.5);
        assert!(moving.morphing);
        assert_eq!((moving.scale_x, moving.scale_y), (1.05, 0.975));
        let max = liquid_stretch(3500.0, 1.0);
        assert_eq!(max, liquid_stretch(-500.0, 1.5));
        assert_eq!((max.pull, max.intensity), (0.14, 1.0));
    }

    #[test]
    fn overscroll_is_symmetric_bounded_and_resisted() {
        assert_eq!(rubber_band(0.0, 100.0, 0.55), 0.0);
        assert_eq!(rubber_band(50.0, 0.0, 0.55), 0.0);
        let small = rubber_band(10.0, 100.0, 0.55);
        assert!((small - 5.21327014218).abs() < 1e-9);
        assert_eq!(rubber_band(-10.0, 100.0, 0.55), -small);
        let large = rubber_band(1e6, 100.0, 0.55);
        assert!(small < large && large < 100.0);
    }

    #[test]
    fn projection_and_pause_decay_preserve_direction() {
        assert!((project(1000.0, 0.998) - 499.0).abs() < 1e-9);
        assert!((project(-1000.0, 0.99) + 99.0).abs() < 1e-9);
        assert_eq!(project(1000.0, 1.0), 0.0);
        assert_eq!(project(1000.0, -1.0), 0.0);
        assert_eq!(release_velocity_decay(-2000.0, 18.0), -1400.0);
        assert_eq!(release_velocity_decay(800.0, 18.0), 800.0);
        assert!((release_velocity_decay(-2000.0, 46.0) + 2000.0 / 1_f64.exp()).abs() < 1e-9);
        assert!(release_velocity_decay(1000.0, 300.0) < 0.05);
    }
}
