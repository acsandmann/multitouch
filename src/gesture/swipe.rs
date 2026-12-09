use super::frame::is_active_finger;
use crate::{Contact, Point};

#[derive(Debug)]
pub(super) struct SwipeCentroid {
  previous: Vec<(i32, Point)>,
  offset: Point,
  tracked: Point,
}

impl SwipeCentroid {
  pub(super) fn new() -> Self {
    Self {
      previous: Vec::with_capacity(32), // MultitouchSupport's native frame limit.
      offset: Point::ZERO,
      tracked: Point::ZERO,
    }
  }

  pub(super) fn update(&mut self, contacts: &[Contact], count: usize, centroid: Point) -> Point {
    let fingers = contacts.iter().filter(|contact| is_active_finger(contact)).map(|contact| (contact.id, contact.normalized.position));
    if !self.previous.is_empty() && (self.previous.len() != count || !fingers.clone().zip(&self.previous).all(|((id, _), (previous, _))| id == *previous)) {
      // Motion of the shared contacts survives a membership change. If the
      // cluster is replaced, hold its position and establish a new anchor.
      let (mut total, mut shared) = (Point::ZERO, 0);
      for (id, old) in &self.previous {
        if let Some((_, new)) = fingers.clone().find(|(current, _)| current == id) {
          total.x += new.x - old.x;
          total.y += new.y - old.y;
          shared += 1;
        }
      }
      let delta = if shared >= 2 || (shared == 1 && self.previous.len().min(count) == 1) {
        Point::new(total.x / shared as f32, total.y / shared as f32)
      } else {
        Point::ZERO
      };
      self.offset = Point::new(self.tracked.x + delta.x - centroid.x, self.tracked.y + delta.y - centroid.y);
    }
    self.previous.clear();
    self.previous.extend(fingers);
    self.tracked = Point::new(centroid.x + self.offset.x, centroid.y + self.offset.y);
    self.tracked
  }

  pub(super) fn reset(&mut self) {
    self.previous.clear();
    self.offset = Point::ZERO;
    self.tracked = Point::ZERO;
  }
}
