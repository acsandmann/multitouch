use crate::{Contact, Point};

#[inline]
pub(super) fn is_active_finger(contact: &Contact) -> bool { !contact.is_palm() && contact.state().is_active() }

pub(super) const NATIVE_CONTACT_LIMIT: usize = 32;

#[derive(Clone, Copy, Debug)]
pub(super) struct FingerPosition {
  pub(super) id: i32,
  pub(super) point: Point,
}

/// Measurements of one frame's active, non-palm fingers.
///
/// Equivalent to running `ContactFilter::active_fingers` followed by
/// `centroid`, `max_inter_finger_distance` and `inter_finger_angle`, but done
/// with pair geometry deferred until needed. Only positions and IDs are
/// copied into reusable storage.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
  pub(super) count: usize,
  pub(super) centroid: Point,
  pub(super) distance: f32,
  pub(super) angle: f32,
}

impl Frame {
  pub(super) fn measure(contacts: &[Contact], fingers: &mut Vec<FingerPosition>) -> Self {
    fingers.clear();
    let (mut sum_x, mut sum_y) = (0.0_f32, 0.0_f32);
    for contact in contacts.iter().filter(|contact| is_active_finger(contact)) {
      let point = contact.normalized.position;
      fingers.push(FingerPosition { id: contact.id, point });
      sum_x += point.x;
      sum_y += point.y;
    }
    let count = fingers.len();
    Self {
      count,
      centroid: if count == 0 { Point::ZERO } else { Point::new(sum_x / count as f32, sum_y / count as f32) },
      distance: 0.0,
      angle: 0.0,
    }
  }

  pub(super) fn measure_geometry(&mut self, fingers: &[FingerPosition], distance: bool, angle: bool) {
    // Track the farthest pair by squared distance (first pair wins ties,
    // strictly-greater from zero, as in Subsurface) and take one square
    // root at the end.
    let mut best_sq = 0.0_f32;
    let mut best = (0.0_f32, 0.0_f32);
    for (i, a) in fingers.iter().enumerate() {
      for b in &fingers[i + 1..] {
        let (dx, dy) = (b.point.x - a.point.x, b.point.y - a.point.y);
        let sq = dx * dx + dy * dy;
        if sq > best_sq {
          best_sq = sq;
          best = (dx, dy);
        }
      }
    }
    if angle {
      self.angle = best.1.atan2(best.0);
    }
    if distance {
      self.distance = best_sq.sqrt();
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{ContactFilter, ContactState, Finger, Hand, Vector};

  fn contact(x: f32, y: f32, state: ContactState, finger: Option<Finger>) -> Contact {
    Contact::new(
      0,
      0.0,
      0,
      state,
      finger,
      Some(Hand::Right),
      Vector::new(Point::new(x, y), Point::ZERO),
      0.0,
      0.0,
      0.0,
      0.0,
      0.0,
      Vector::new(Point::ZERO, Point::ZERO),
      0.0,
    )
  }

  /// The allocation-free per-frame path must agree with the public filter API.
  #[test]
  fn frame_measure_matches_contact_filter() {
    let frames: Vec<Vec<Contact>> = vec![
      vec![],
      vec![contact(0.5, 0.5, ContactState::Touching, Some(Finger::Index))],
      vec![
        contact(0.1, 0.2, ContactState::Touching, Some(Finger::Index)),
        contact(0.9, 0.7, ContactState::Making, Some(Finger::Middle)),
        contact(0.5, 0.5, ContactState::Hovering, Some(Finger::Ring)),
        contact(0.4, 0.4, ContactState::Touching, None),
        contact(0.3, 0.8, ContactState::Touching, Some(Finger::Pinky)),
      ],
      vec![
        contact(0.5, 0.5, ContactState::Touching, Some(Finger::Index)),
        contact(0.5, 0.5, ContactState::Touching, Some(Finger::Middle)),
      ],
    ];

    let mut fingers = Vec::with_capacity(NATIVE_CONTACT_LIMIT);
    for frame in frames {
      let expected = ContactFilter::active_fingers(&frame);
      let mut m = Frame::measure(&frame, &mut fingers);
      m.measure_geometry(&fingers, true, true);
      assert_eq!(m.count, expected.len());
      let c = ContactFilter::centroid(&expected);
      assert_eq!((m.centroid.x, m.centroid.y), (c.x, c.y));
      let d = ContactFilter::max_inter_finger_distance(&expected);
      assert!((m.distance - d).abs() < 1e-6, "{} vs {d}", m.distance);
      let a = ContactFilter::inter_finger_angle(&expected).unwrap_or(0.0);
      assert_eq!(m.angle, a);
    }
  }
}
