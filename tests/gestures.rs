use multitouch::{Contact, ContactState, Finger, FingerCountChange, GestureEndReason, GestureEvent, GesturePhase, GestureRecognizer, GestureTypes, Hand, Point, Vector};

fn contact(x: f32, y: f32, id: i32, finger: Option<Finger>) -> Contact {
  Contact::new(
    0,
    0.0,
    id,
    ContactState::Touching,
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

fn two(a: (f32, f32), b: (f32, f32)) -> [Contact; 2] { [contact(a.0, a.1, 1, Some(Finger::Index)), contact(b.0, b.1, 2, Some(Finger::Middle))] }

#[test]
fn swipe_begins_and_changes() {
  let mut r = GestureRecognizer::new(2);
  assert_eq!(r.process(&two((0.3, 0.5), (0.4, 0.5))).unwrap().phase(), GesturePhase::Determining);

  let event = r.process(&two((0.4, 0.5), (0.5, 0.5))).unwrap();
  let GestureEvent::Swipe(event) = event else { panic!("expected swipe") };
  assert_eq!(event.phase, GesturePhase::Began);
  assert!(event.translation.x > 0.0);

  let event = r.process(&two((0.5, 0.5), (0.6, 0.5))).unwrap();
  let GestureEvent::Swipe(event) = event else { panic!("expected changed swipe") };
  assert_eq!(event.phase, GesturePhase::Changed);
}

#[test]
fn magnify_has_priority_over_swipe() {
  let mut r = GestureRecognizer::new(2);
  let _ = r.process(&two((0.45, 0.5), (0.55, 0.5)));
  let event = r.process(&two((0.35, 0.5), (0.75, 0.5))).unwrap();
  assert!(matches!(event, GestureEvent::Magnify(_)));
}

#[test]
fn rotation_is_detected_and_can_be_disabled() {
  let mut r = GestureRecognizer::new(2);
  let _ = r.process(&two((0.3, 0.5), (0.7, 0.5)));
  let event = r.process(&two((0.3268, 0.4), (0.6732, 0.6))).unwrap();
  assert!(matches!(event, GestureEvent::Rotation(_)));

  let mut r = GestureRecognizer::new(2).with_gesture_types(GestureTypes::SWIPE | GestureTypes::MAGNIFY);
  let _ = r.process(&two((0.3, 0.5), (0.7, 0.5)));
  let event = r.process(&two((0.3268, 0.4), (0.6732, 0.6))).unwrap();
  assert_eq!(event.phase(), GesturePhase::Determining);
}

#[test]
fn unresolved_lift_and_timeout_are_reported() {
  let mut r = GestureRecognizer::new(2);
  let _ = r.process(&two((0.5, 0.5), (0.6, 0.5)));
  assert!(matches!(r.process(&[]), Some(GestureEvent::UnresolvedEnded(GestureEndReason::Lifted))));

  let mut r = GestureRecognizer::new(2);
  let _ = r.process(&two((0.5, 0.5), (0.6, 0.5)));
  assert_eq!(r.timeout(), Some(GestureEvent::UnresolvedEnded(GestureEndReason::TimedOut)));
}

#[test]
fn resolved_gesture_is_sticky_until_below_two_fingers() {
  let mut r = GestureRecognizer::new(2);
  let _ = r.process(&two((0.3, 0.5), (0.4, 0.5)));
  let _ = r.process(&two((0.4, 0.5), (0.5, 0.5)));

  let three = [
    contact(0.4, 0.5, 1, Some(Finger::Index)),
    contact(0.5, 0.5, 2, Some(Finger::Middle)),
    contact(0.6, 0.5, 3, Some(Finger::Ring)),
  ];
  let event = r.process(&three).unwrap();
  let GestureEvent::Swipe(event) = event else { panic!("expected swipe") };
  assert_eq!(event.phase, GesturePhase::Changed);
  assert_eq!(event.finger_count, 3);

  let one = [contact(0.5, 0.5, 1, Some(Finger::Index))];
  let GestureEvent::Swipe(event) = r.process(&one).unwrap() else { panic!("expected ended swipe") };
  assert_eq!(event.phase, GesturePhase::Ended(GestureEndReason::Lifted));
}

#[test]
fn exact_count_mode_reports_count_change() {
  let mut r = GestureRecognizer::new(3).with_exact_finger_count(true);
  let origin = [
    contact(0.3, 0.5, 1, Some(Finger::Index)),
    contact(0.4, 0.5, 2, Some(Finger::Middle)),
    contact(0.5, 0.5, 3, Some(Finger::Ring)),
  ];
  let moved = [
    contact(0.4, 0.5, 1, Some(Finger::Index)),
    contact(0.5, 0.5, 2, Some(Finger::Middle)),
    contact(0.6, 0.5, 3, Some(Finger::Ring)),
  ];
  let _ = r.process(&origin);
  assert_eq!(r.process(&moved).unwrap().phase(), GesturePhase::Began);

  let event = r.process(&two((0.4, 0.5), (0.5, 0.5))).unwrap();
  assert_eq!(event.phase(), GesturePhase::Ended(GestureEndReason::FingerCountChanged(FingerCountChange::Decreased)));
}

#[test]
fn activation_after_finger_count_decrease_is_blocked() {
  let mut r = GestureRecognizer::new(2);
  let three = [
    contact(0.3, 0.5, 1, Some(Finger::Index)),
    contact(0.4, 0.5, 2, Some(Finger::Middle)),
    contact(0.5, 0.5, 3, Some(Finger::Ring)),
  ];
  let _ = r.process(&three);
  assert!(r.process(&two((0.4, 0.5), (0.5, 0.5))).is_none());
  assert!(r.process(&two((0.5, 0.5), (0.6, 0.5))).is_none());
}

#[test]
fn swipe_translation_follows_shared_contacts_when_fingers_change() {
  let mut r = GestureRecognizer::new(2).with_gesture_types(GestureTypes::SWIPE);
  r.process(&two((0.1, 0.5), (0.2, 0.5)));
  r.process(&two((0.2, 0.5), (0.3, 0.5)));

  let [a, b] = two((0.25, 0.5), (0.35, 0.5));
  let far = contact(0.95, 0.5, 3, Some(Finger::Ring));
  let Some(GestureEvent::Swipe(added)) = r.process(&[b, far, a]) else { panic!("expected swipe") };
  assert_eq!(added.finger_count, 3);
  assert!((added.centroid.x - (0.25 + 0.35 + 0.95) / 3.0).abs() < 1e-6);
  assert!((added.translation.x - 0.15).abs() < 1e-6);

  let Some(GestureEvent::Swipe(lifted)) = r.process(&[a, b]) else { panic!("expected swipe") };
  assert_eq!(lifted.finger_count, 2);
  assert!((lifted.translation.x - added.translation.x).abs() < 1e-6);

  let Some(GestureEvent::Swipe(replaced)) = r.process(&[a, far]) else { panic!("expected swipe") };
  assert!((replaced.translation.x - lifted.translation.x).abs() < 1e-6);
}

#[test]
fn replacement_during_determining_does_not_begin_a_swipe() {
  let mut r = GestureRecognizer::new(2).with_gesture_types(GestureTypes::SWIPE);
  let [a, b] = two((0.1, 0.5), (0.2, 0.5));
  r.process(&[a, b]);
  let mut replacement = contact(0.7, 0.5, 3, Some(Finger::Ring));
  assert_eq!(r.process(&[a, replacement]).unwrap().phase(), GesturePhase::Determining);

  let mut moved = a;
  moved.normalized.position.x += 0.1;
  replacement.normalized.position.x += 0.1;
  let Some(GestureEvent::Swipe(event)) = r.process(&[moved, replacement]) else {
    panic!("expected swipe")
  };
  assert_eq!(event.phase, GesturePhase::Began);
  assert!((event.translation.x - 0.1).abs() < 1e-6);
}

#[test]
fn swipe_release_velocity_uses_recent_capture_timestamps() {
  let mut r = GestureRecognizer::new(2).with_gesture_types(GestureTypes::SWIPE);
  let frames = [(0.000, 0.10), (0.080, 0.28), (0.200, 0.32), (0.217, 0.354), (0.245, 0.410)];
  for (time, x) in frames {
    r.process_at(&two((x, 0.5), (x + 0.1, 0.5)), 1_000.0 + time);
  }
  let Some(GestureEvent::Swipe(event)) = r.process_at(&[], 1_000.255) else {
    panic!("expected swipe release")
  };
  assert_eq!(event.phase, GesturePhase::Ended(GestureEndReason::Lifted));
  assert!((event.velocity.x - 2.0).abs() < 1e-5);
  assert_eq!(event.velocity.y, 0.0);
  assert!((event.translation.x - 0.31).abs() < 1e-6);
}

#[test]
fn swipe_release_velocity_is_zero_after_a_gap_or_clock_reset() {
  for release in [10.25, 9.9] {
    let mut r = GestureRecognizer::new(2).with_gesture_types(GestureTypes::SWIPE);
    r.process_at(&two((0.1, 0.5), (0.2, 0.5)), 10.0);
    r.process_at(&two((0.2, 0.5), (0.3, 0.5)), 10.01);
    let Some(GestureEvent::Swipe(event)) = r.process_at(&[], release) else {
      panic!("expected swipe release")
    };
    assert_eq!(event.velocity, Point::ZERO);
  }
}

#[test]
fn regular_process_uses_contact_time_for_motion() {
  let mut r = GestureRecognizer::new(2).with_gesture_types(GestureTypes::SWIPE);
  let origin = two((0.1, 0.5), (0.2, 0.5)).map(|mut contact| {
    contact.timestamp = 1.0;
    contact
  });
  let moved = two((0.2, 0.5), (0.3, 0.5)).map(|mut contact| {
    contact.timestamp = 1.02;
    contact
  });
  r.process(&origin);
  let Some(GestureEvent::Swipe(event)) = r.process(&moved) else { panic!("expected swipe") };
  assert!((event.velocity.x - 5.0).abs() < 1e-5);
}

#[test]
fn reset_and_timeout_clear_finger_count_history() {
  for end in [GestureRecognizer::reset, GestureRecognizer::timeout] {
    let mut r = GestureRecognizer::new(2);
    let [a, b] = two((0.1, 0.5), (0.2, 0.5));
    r.process(&[a, b, contact(0.3, 0.5, 3, Some(Finger::Ring))]);
    assert!(r.process(&[a, b]).is_none());
    assert!(end(&mut r).is_none());
    assert_eq!(r.process(&[a, b]).unwrap().phase(), GesturePhase::Determining);
  }
}

#[test]
fn enabling_magnify_mid_gesture_preserves_origin_and_previous_distance() {
  let mut r = GestureRecognizer::new(2).with_gesture_types(GestureTypes::SWIPE);
  r.process_at(&two((0.45, 0.5), (0.55, 0.5)), 1.0);
  r.process_at(&two((0.425, 0.5), (0.575, 0.5)), 1.01);
  r.recognized_gesture_types |= GestureTypes::MAGNIFY;
  let Some(GestureEvent::Magnify(event)) = r.process_at(&two((0.35, 0.5), (0.65, 0.5)), 1.03) else {
    panic!("expected magnify")
  };
  assert_eq!(event.phase, GesturePhase::Began);
  assert!((event.origin_distance - 0.1).abs() < 1e-6);
  assert!((event.velocity - 7.5).abs() < 1e-5);
}
