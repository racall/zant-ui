//! Switch drag geometry and release decisions, in logical pixels.
use super::ToggleData;
use crate::core::events::PointerEvent;
use crate::core::geometry::Rect;

pub(crate) fn travel(apple: bool) -> f32 {
    let (width, _, thumb) = super::sizes(apple);
    width - 4. - thumb
}

pub(crate) fn begin(data: &mut ToggleData, x: f32, now: i64, travel: f32) {
    if let Some(thumb) = &mut data.thumb {
        data.pressed = true;
        thumb.begin(x, thumb.value() * travel, now);
    }
}

pub(crate) fn follow(data: &mut ToggleData, x: f32, now: i64, travel: f32) -> bool {
    let Some(thumb) = &mut data.thumb else {
        return false;
    };
    let Some(drag) = &mut thumb.drag else {
        return false;
    };
    let value = drag.sample(x, now);
    drag.moved() && thumb.follow(f64::from((value / travel).clamp(0.0, 1.0)))
}

pub(crate) fn release(
    data: &mut ToggleData,
    bounds: Rect,
    p: PointerEvent,
    now: i64,
    travel: f32,
) -> Option<bool> {
    data.pressed = false;
    let thumb = data.thumb.as_mut()?;
    let drag = thumb.drag.as_mut()?;
    drag.sample(p.x, now);
    let (checked, velocity) = if drag.moved() {
        (
            drag.projected(now) >= travel * 0.5,
            drag.velocity(now) / f64::from(travel),
        )
    } else {
        (
            data.checked ^ bounds.contains(p.x, p.y),
            thumb.position.spring.velocity(),
        )
    };
    thumb.snap_to(f64::from(checked), velocity);
    (checked != data.checked).then_some(checked)
}
