//! Shared control timing and gesture policy.
use crate::motion::{
    project,
    track::{Drag, Track},
};

impl Drag {
    pub(crate) fn moved(&self) -> bool {
        self.distance >= 3.0
    }

    pub(crate) fn projected(&self, now: i64) -> f32 {
        self.position() + project(self.velocity(now), 0.99) as f32
    }
}

impl Track {
    pub(crate) fn snap_to(&mut self, target: f64, velocity: f64) {
        self.release(target, velocity.clamp(-12.0, 12.0));
    }
}

pub(super) fn control_curve(theme: crate::theme::Theme) -> crate::motion::easing::Easing {
    use crate::motion::easing::Easing;
    if theme.apple_controls {
        Easing::EaseOutQuint
    } else {
        Easing::EaseInOut
    }
}
