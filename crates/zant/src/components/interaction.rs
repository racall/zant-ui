//! Retained, clock-driven control motion. Positions use control units (a
//! fraction or a fractional item index), pointer samples use logical pixels.
use crate::motion::{AppleSpring, Spring, project, release_velocity_decay};

pub(crate) struct TimedSpring {
    pub spring: Spring,
    last: Option<i64>,
}

impl TimedSpring {
    pub fn new(value: f64, preset: AppleSpring) -> Self {
        Self {
            spring: Spring::new(value, preset).with_precision(0.001, 0.02),
            last: None,
        }
    }

    pub fn tick(&mut self, target: f64, now: i64) -> bool {
        self.spring.retarget(target);
        let dt = (now - self.last.unwrap_or(now)) as f64 * 0.001;
        let active = self.spring.step(dt);
        self.last = active.then_some(now);
        active
    }
}

#[derive(Default)]
pub(crate) struct Drag {
    start: f32,
    last: f32,
    time: i64,
    speed: f64,
    origin: f32,
    pub moved: bool,
}

impl Drag {
    pub fn sample(&mut self, x: f32, now: i64) -> f32 {
        if x != self.last {
            let dt = now - self.time;
            if dt > 0 {
                self.speed = f64::from(x - self.last) * 1000.0 / dt as f64;
            }
            self.time = now;
            self.last = x;
        }
        self.moved |= (x - self.start).abs() >= 3.0;
        self.origin + (x - self.start)
    }

    pub fn velocity(&self, now: i64) -> f64 {
        release_velocity_decay(self.speed, (now - self.time) as f64)
    }

    pub fn projected(&self, now: i64) -> f32 {
        self.origin + self.last - self.start + project(self.velocity(now), 0.99) as f32
    }
}

pub(crate) struct Track {
    pub position: TimedSpring,
    pub lift: TimedSpring,
    pub drag: Option<Drag>,
}

impl Track {
    pub fn new(value: f64) -> Self {
        Self {
            position: TimedSpring::new(value, AppleSpring::Snappy),
            lift: TimedSpring::new(0.0, AppleSpring::Interactive),
            drag: None,
        }
    }

    pub fn begin(&mut self, x: f32, origin: f32, now: i64) {
        self.drag = Some(Drag {
            start: x,
            last: x,
            time: now,
            origin,
            ..Default::default()
        });
        self.position.spring.set_preset(AppleSpring::Interactive);
    }

    /// Unchanged samples at a clamped edge do not wake a resting control.
    pub fn follow(&mut self, target: f64) -> bool {
        if self.position.spring.target() == target {
            return false;
        }
        self.position.spring.retarget(target);
        true
    }

    pub fn tick_selection(&mut self, selected: f64, now: i64) -> bool {
        let target = if self.drag.is_some() {
            self.position.spring.target()
        } else {
            selected
        };
        self.tick(target, now)
    }

    pub fn release(&mut self, target: f64, velocity: f64) {
        self.drag = None;
        self.position.spring.set_preset(AppleSpring::Snappy);
        self.position
            .spring
            .retarget_with_velocity(target, velocity.clamp(-12.0, 12.0));
    }

    pub fn tick(&mut self, target: f64, now: i64) -> bool {
        let moving = self.position.tick(target, now);
        self.lift
            .tick(f64::from(self.drag.is_some() || moving), now)
            || moving
    }

    pub fn value(&self) -> f32 {
        self.position.spring.value() as f32
    }
    pub fn lifted(&self) -> f32 {
        self.lift.spring.value().clamp(0.0, 1.0) as f32
    }
}
