use std::time::{Duration, Instant};

use super::{
  emit::{angle_difference, tracked_event},
  event::{FingerCountChange, GestureEndReason, GestureEvent, GesturePhase},
  frame::{FingerPosition, Frame, NATIVE_CONTACT_LIMIT},
  kinds::GestureTypes,
  swipe::SwipeCentroid,
};
use crate::{Contact, Point};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GestureKind {
  Swipe,
  Magnify,
  Rotation,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Sample {
  pub(super) frame: Frame,
  pub(super) swipe_centroid: Point,
  pub(super) time: Instant,
}

#[derive(Clone, Copy, Debug)]
struct Tracking {
  origin: Frame,
  last: Sample,
  kind: Option<GestureKind>,
}

#[derive(Debug)]
pub struct GestureRecognizer {
  pub required_finger_count: usize,
  pub requires_exact_finger_count_to_continue: bool,
  pub disallow_activation_from_finger_count_decrease: bool,
  pub recognized_gesture_types: GestureTypes,
  pub minimum_swipe_translation: f32,
  pub minimum_magnification_distance: f32,
  pub minimum_rotation: f32,
  pub inactivity_timeout: Duration,

  tracking: Option<Tracking>,
  previous_active_finger_count: usize,
  finger_count_decreased_in_current_touch_sequence: bool,
  fingers: Vec<FingerPosition>,
  swipe_centroid: SwipeCentroid,
}

impl Default for GestureRecognizer {
  fn default() -> Self { Self::new(2) }
}

impl GestureRecognizer {
  pub fn new(finger_count: usize) -> Self {
    Self {
      required_finger_count: finger_count,
      requires_exact_finger_count_to_continue: false,
      disallow_activation_from_finger_count_decrease: true,
      recognized_gesture_types: GestureTypes::ALL,
      minimum_swipe_translation: 0.08,
      minimum_magnification_distance: 0.1,
      minimum_rotation: 0.15,
      inactivity_timeout: Duration::from_millis(250),
      tracking: None,
      previous_active_finger_count: 0,
      finger_count_decreased_in_current_touch_sequence: false,
      fingers: Vec::with_capacity(NATIVE_CONTACT_LIMIT),
      swipe_centroid: SwipeCentroid::new(),
    }
  }

  pub fn with_gesture_types(mut self, types: GestureTypes) -> Self {
    self.recognized_gesture_types = types;
    self
  }

  pub fn with_exact_finger_count(mut self, exact: bool) -> Self {
    self.requires_exact_finger_count_to_continue = exact;
    self
  }

  pub fn process(&mut self, contacts: &[Contact]) -> Option<GestureEvent> {
    let mut frame = Frame::measure(contacts, &mut self.fingers);
    let count = frame.count;
    let now = Instant::now();

    if count == 0 {
      self.finger_count_decreased_in_current_touch_sequence = false;
    } else if count < self.previous_active_finger_count {
      self.finger_count_decreased_in_current_touch_sequence = true;
    }
    self.previous_active_finger_count = count;

    if let Some(Tracking { origin, last, kind: Some(kind) }) = self.tracking {
      if !self.should_continue_resolved_gesture(count) {
        let reason = if count < 2 {
          GestureEndReason::Lifted
        } else {
          GestureEndReason::FingerCountChanged(if count > self.required_finger_count {
            FingerCountChange::Increased
          } else {
            FingerCountChange::Decreased
          })
        };
        return self.end(reason);
      }
      let swipe_centroid = match kind {
        GestureKind::Swipe => self.swipe_centroid.update(&mut self.fingers, frame.centroid),
        GestureKind::Magnify => {
          frame.measure_geometry(&self.fingers, true, false);
          frame.centroid
        }
        GestureKind::Rotation => {
          frame.measure_geometry(&self.fingers, false, true);
          frame.centroid
        }
      };
      let current = Sample { frame, swipe_centroid, time: now };
      let event = tracked_event(kind, GesturePhase::Changed, origin, last, current);
      self.tracking = Some(Tracking {
        origin,
        last: current,
        kind: Some(kind),
      });
      return Some(event);
    }

    if count != self.required_finger_count {
      let reason = if count < self.required_finger_count {
        GestureEndReason::Lifted
      } else {
        GestureEndReason::Cancelled
      };
      return self.end(reason);
    }
    if self.disallow_activation_from_finger_count_decrease && self.finger_count_decreased_in_current_touch_sequence {
      return None;
    }

    frame.measure_geometry(&self.fingers, true, true);
    let centroid = frame.centroid;
    let swipe_centroid = self.swipe_centroid.update(&mut self.fingers, centroid);
    let current = Sample { frame, swipe_centroid, time: now };

    if let Some(tracking) = &mut self.tracking {
      let origin = tracking.origin;
      let types = self.recognized_gesture_types;
      let kind = if types.contains(GestureTypes::MAGNIFY) && (frame.distance - origin.distance).abs() > self.minimum_magnification_distance {
        Some(GestureKind::Magnify)
      } else if types.contains(GestureTypes::ROTATION) && angle_difference(origin.angle, frame.angle).abs() > self.minimum_rotation {
        Some(GestureKind::Rotation)
      } else if types.contains(GestureTypes::SWIPE) && (swipe_centroid.x - origin.centroid.x).hypot(swipe_centroid.y - origin.centroid.y) > self.minimum_swipe_translation {
        Some(GestureKind::Swipe)
      } else {
        None
      };
      let last = std::mem::replace(&mut tracking.last, current);
      tracking.kind = kind;
      if let Some(kind) = kind {
        return Some(tracked_event(kind, GesturePhase::Began, origin, last, current));
      }
    } else {
      self.tracking = Some(Tracking {
        origin: frame,
        last: current,
        kind: None,
      });
    }
    Some(GestureEvent::Determining { centroid, finger_count: count })
  }

  pub fn reset(&mut self) -> Option<GestureEvent> { self.end(GestureEndReason::Cancelled) }

  pub fn timeout(&mut self) -> Option<GestureEvent> { self.end(GestureEndReason::TimedOut) }

  fn should_continue_resolved_gesture(&self, count: usize) -> bool {
    if self.requires_exact_finger_count_to_continue {
      count == self.required_finger_count
    } else {
      count >= 2
    }
  }

  fn end(&mut self, reason: GestureEndReason) -> Option<GestureEvent> {
    let tracking = self.tracking.take()?;
    self.swipe_centroid.reset();
    let Some(kind) = tracking.kind else { return Some(GestureEvent::UnresolvedEnded(reason)) };
    let mut current = tracking.last;
    current.frame.count = self.previous_active_finger_count;
    Some(tracked_event(kind, GesturePhase::Ended(reason), tracking.origin, tracking.last, current))
  }
}
