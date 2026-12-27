//! Animation: springs, easing curves and `Animated` (see docs/motion.md).

pub mod easing;
// The module keeps the name of its directory (`motion::motion`).
#[allow(clippy::module_inception)]
pub mod motion;
pub mod spring;
pub(crate) mod track;

pub use spring::{
    AppleSpring, LiquidStretch, Spring, liquid_stretch, project, release_velocity_decay,
    rubber_band,
};
