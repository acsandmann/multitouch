use std::f32::consts::PI;

use super::{
  event::{GestureEvent, GesturePhase, MagnifyEvent, RotationEvent, SwipeEvent},
  frame::Frame,
  recognizer::{GestureKind, Sample},
};
use crate::Point;

pub(super) fn tracked_event(kind: GestureKind, phase: GesturePhase, origin: Frame, last: Sample, current: Sample) -> GestureEvent {
  let Frame {
    centroid,
    distance,
    angle,
    count: finger_count,
  } = current.frame;
  let dt = current.time.since(last.time) as f32;

  match kind {
    GestureKind::Swipe => {
      let translation = Point::new(current.swipe_centroid.x - origin.centroid.x, current.swipe_centroid.y - origin.centroid.y);
      let velocity = if dt > 0.0 {
        Point::new((current.swipe_centroid.x - last.swipe_centroid.x) / dt, (current.swipe_centroid.y - last.swipe_centroid.y) / dt)
      } else {
        Point::ZERO
      };
      GestureEvent::Swipe(SwipeEvent {
        phase,
        translation,
        velocity,
        centroid,
        angle: translation.y.atan2(translation.x),
        distance: translation.x.hypot(translation.y),
        finger_count,
      })
    }
    GestureKind::Magnify => {
      let velocity = if dt > 0.0 { (distance - last.frame.distance) / dt } else { 0.0 };
      GestureEvent::Magnify(MagnifyEvent {
        phase,
        distance,
        origin_distance: origin.distance,
        velocity,
        centroid,
        finger_count,
      })
    }
    GestureKind::Rotation => {
      let rotation = angle_difference(origin.angle, angle);
      let velocity = if dt > 0.0 { angle_difference(last.frame.angle, angle) / dt } else { 0.0 };
      GestureEvent::Rotation(RotationEvent {
        phase,
        rotation,
        velocity,
        centroid,
        finger_count,
      })
    }
  }
}

pub(super) fn angle_difference(a: f32, b: f32) -> f32 {
  let mut diff = b - a;
  while diff > PI {
    diff -= 2.0 * PI;
  }
  while diff < -PI {
    diff += 2.0 * PI;
  }
  diff
}
