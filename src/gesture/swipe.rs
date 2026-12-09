use super::frame::{FingerPosition, NATIVE_CONTACT_LIMIT};
use crate::Point;

#[derive(Debug)]
pub(super) struct SwipeCentroid {
  previous: Vec<FingerPosition>,
  offset: Point,
  tracked: Point,
}

impl SwipeCentroid {
  pub(super) fn new() -> Self {
    Self {
      previous: Vec::with_capacity(NATIVE_CONTACT_LIMIT),
      offset: Point::ZERO,
      tracked: Point::ZERO,
    }
  }

  pub(super) fn update(&mut self, fingers: &mut Vec<FingerPosition>, centroid: Point) -> Point {
    if !self.previous.is_empty() && (self.previous.len() != fingers.len() || !fingers.iter().zip(&self.previous).all(|(a, b)| a.id == b.id)) {
      // Motion of the shared contacts survives a membership change. If the
      // cluster is replaced, hold its position and establish a new anchor.
      let (mut total, mut shared) = (Point::ZERO, 0);
      for old in &self.previous {
        if let Some(new) = fingers.iter().find(|current| current.id == old.id) {
          total.x += new.point.x - old.point.x;
          total.y += new.point.y - old.point.y;
          shared += 1;
        }
      }
      let delta = if shared >= 2 || (shared == 1 && self.previous.len().min(fingers.len()) == 1) {
        Point::new(total.x / shared as f32, total.y / shared as f32)
      } else {
        Point::ZERO
      };
      self.offset = Point::new(self.tracked.x + delta.x - centroid.x, self.tracked.y + delta.y - centroid.y);
    }
    std::mem::swap(&mut self.previous, fingers);
    self.tracked = Point::new(centroid.x + self.offset.x, centroid.y + self.offset.y);
    self.tracked
  }

  pub(super) fn reset(&mut self) {
    self.previous.clear();
    self.offset = Point::ZERO;
    self.tracked = Point::ZERO;
  }
}
