//! Isolate the process-wide motion switch from other animation tests.
use zant::motion::{AppleSpring, Spring, liquid_stretch, motion};

#[test]
fn reduced_motion_settles_in_flight_and_new_targets_immediately() {
    let mut spring = Spring::new(0.0, AppleSpring::Interactive);
    spring.retarget(100.0);
    assert!(spring.step(0.016));
    motion::set_enabled(false);
    assert!(!spring.step(0.0));
    assert_eq!((spring.value(), spring.velocity()), (100.0, 0.0));
    spring.retarget_with_velocity(-50.0, 100.0);
    assert_eq!((spring.value(), spring.velocity()), (-50.0, 0.0));
    assert!(!spring.is_animating());
    let stretch = liquid_stretch(1000.0, 1.0);
    assert_eq!((stretch.scale_x, stretch.scale_y), (1.0, 1.0));
    assert!(!stretch.morphing);
    motion::set_enabled(true);
}
